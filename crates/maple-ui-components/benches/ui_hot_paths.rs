use criterion::{black_box, criterion_group, criterion_main, BatchSize, Criterion};
use maple_ui_components::{Button, Container, HudWidgetRow, Switch, VirtualList};
use maple_ui_core::{
    Component, ComponentId, ContainerLayout, Dimension, Key, LayoutItem, Painter, Point, Rect,
    Theme, UiEvent, UiTree,
};
use maple_ui_render::CommandBuffer;

fn layout_tree() -> UiTree {
    let root = ComponentId(1);
    let mut tree = UiTree::new(1280.0, 720.0, 2.0);
    tree.add(None, Box::new(Container::new(root))).unwrap();
    tree.set_container_layout(root, ContainerLayout::column(4.0));
    for row in 0..12_u64 {
        let row_id = ComponentId(100 + row * 10);
        tree.add(Some(root), Box::new(Container::new(row_id)))
            .unwrap();
        tree.set_container_layout(row_id, ContainerLayout::row(6.0));
        tree.set_layout_item(
            row_id,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(28.0),
                ..LayoutItem::default()
            },
        );
        for column in 0..4_u64 {
            let button_id = ComponentId(row_id.0 + column + 1);
            tree.add(
                Some(row_id),
                Box::new(Button::new(button_id, format!("Control {row}-{column}"))),
            )
            .unwrap();
            tree.set_layout_item(
                button_id,
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    ..LayoutItem::default()
                },
            );
        }
    }
    tree.layout();
    tree
}

fn input_tree() -> UiTree {
    let mut tree = UiTree::new(960.0, 540.0, 1.0);
    for index in 0..64_u64 {
        let column = (index % 8) as f32;
        let row = (index / 8) as f32;
        let mut button = Button::new(ComponentId(index + 1), format!("Button {index}"));
        button.set_bounds(Rect::new(column * 116.0, row * 44.0, 108.0, 34.0));
        tree.add(None, Box::new(button)).unwrap();
    }
    tree
}

fn render_tree() -> UiTree {
    let mut tree = UiTree::new(960.0, 540.0, 1.0);
    for index in 0..32_u64 {
        let x = (index % 4) as f32 * 234.0;
        let y = (index / 4) as f32 * 62.0;
        let mut widget = HudWidgetRow::new(
            ComponentId(index + 1),
            format!("HUD widget {index}"),
            "Visible, selectable and configurable",
        );
        widget.set_bounds(Rect::new(x, y, 224.0, 54.0));
        widget.set_selected(index == 7);
        tree.add(None, Box::new(widget)).unwrap();
    }
    tree
}

fn large_virtual_list_tree() -> UiTree {
    let mut tree = UiTree::new(480.0, 360.0, 1.0);
    tree.add(
        None,
        Box::new(VirtualList::new(
            ComponentId(900),
            (0..10_000).map(|index| format!("Cosmetic item {index:05}")),
        )),
    )
    .unwrap();
    tree.set_layout_item(ComponentId(900), LayoutItem::fixed(300.0, 300.0));
    tree.layout();
    tree
}

fn ui_hot_paths(criterion: &mut Criterion) {
    let mut layout = criterion.benchmark_group("layout");
    layout.bench_function("dirty_12_rows_x_4_controls", |b| {
        b.iter_batched(
            layout_tree,
            |mut tree| {
                tree.invalidate_layout();
                tree.layout();
                black_box(tree);
            },
            BatchSize::SmallInput,
        )
    });
    let mut cached = layout_tree();
    layout.bench_function("cached_12_rows_x_4_controls", |b| {
        b.iter(|| {
            cached.layout();
            black_box(cached.context().viewport());
        })
    });
    layout.finish();

    let mut theme = criterion.benchmark_group("theme");
    let mut same_theme = layout_tree();
    theme.bench_function("same_theme_noop_48_controls", |b| {
        b.iter(|| {
            same_theme.set_theme(Theme::maple_graphite());
            same_theme.layout();
            black_box(same_theme.context().theme().colors.primary);
        })
    });
    let mut changed_theme = layout_tree();
    let mut forest = false;
    theme.bench_function("theme_change_relayout_48_controls", |b| {
        b.iter(|| {
            forest = !forest;
            changed_theme.set_theme(if forest {
                Theme::forest()
            } else {
                Theme::maple_graphite()
            });
            changed_theme.layout();
            black_box(changed_theme.context().theme().colors.primary);
        })
    });
    theme.finish();

    let mut input = criterion.benchmark_group("input");
    let mut routed = input_tree();
    input.bench_function("pointer_capture_64_controls", |b| {
        b.iter(|| {
            let position = Point::new(820.0, 330.0);
            routed.dispatch(UiEvent::PointerDown {
                position,
                button: 0,
            });
            routed.dispatch(UiEvent::PointerUp {
                position,
                button: 0,
            });
            black_box(routed.context().focused());
        })
    });

    let mut updated = UiTree::new(220.0, 60.0, 1.0);
    let mut switch = Switch::new(ComponentId(500), "HUD enabled");
    switch.set_bounds(Rect::new(8.0, 8.0, 180.0, 32.0));
    updated.add(None, Box::new(switch)).unwrap();
    updated.dispatch(UiEvent::PointerDown {
        position: Point::new(20.0, 20.0),
        button: 0,
    });
    updated.dispatch(UiEvent::PointerUp {
        position: Point::new(20.0, 20.0),
        button: 0,
    });
    input.bench_function("switch_keyboard_state_update", |b| {
        b.iter(|| {
            updated.dispatch(UiEvent::KeyDown {
                key: Key::Space,
                shift: false,
            });
            black_box(updated.context().focused());
        })
    });
    input.finish();

    let tree = render_tree();
    let mut commands = CommandBuffer::new();
    tree.paint(&mut commands);
    let mut render = criterion.benchmark_group("render");
    render.bench_function("command_generation_32_hud_rows", |b| {
        b.iter(|| {
            commands.clear();
            tree.paint(&mut commands);
            black_box(commands.commands().len());
        })
    });
    render.bench_function("jni_stream_encode_32_hud_rows", |b| {
        b.iter(|| black_box(commands.encode()))
    });
    render.bench_function("shadow_command_generation_32_surfaces", |b| {
        b.iter(|| {
            commands.clear();
            for index in 0..32_u32 {
                commands.shadow(
                    Rect::new(
                        (index % 8) as f32 * 120.0,
                        (index / 8) as f32 * 64.0,
                        112.0,
                        56.0,
                    ),
                    8.0,
                    6.0,
                    maple_ui_core::Color(0x52000000),
                );
            }
            black_box(commands.commands().len());
        })
    });
    let mut shadow_stream = CommandBuffer::new();
    for index in 0..32_u32 {
        shadow_stream.shadow(
            Rect::new(
                (index % 8) as f32 * 120.0,
                (index / 8) as f32 * 64.0,
                112.0,
                56.0,
            ),
            8.0,
            6.0,
            maple_ui_core::Color(0x52000000),
        );
    }
    render.bench_function("jni_stream_encode_32_shadows", |b| {
        b.iter(|| black_box(shadow_stream.encode()))
    });
    let large_list = large_virtual_list_tree();
    let mut list_commands = CommandBuffer::new();
    render.bench_function("command_generation_virtual_list_10000_items", |b| {
        b.iter(|| {
            list_commands.clear();
            large_list.paint(&mut list_commands);
            black_box(list_commands.commands().len());
        })
    });
    render.bench_function("input_virtual_list_navigation_10000_items", |b| {
        b.iter_batched(
            large_virtual_list_tree,
            |mut tree| {
                tree.focus_component(ComponentId(900));
                tree.dispatch(UiEvent::KeyDown {
                    key: Key::End,
                    shift: false,
                });
                black_box(tree.focused_accessibility());
            },
            BatchSize::SmallInput,
        )
    });
    render.finish();
}

criterion_group!(benches, ui_hot_paths);
criterion_main!(benches);
