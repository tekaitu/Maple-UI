# Maple-UI component showcase

These captures come from the real Rust component tree running through the Maple Minecraft adapter on Minecraft 1.21.11. They are not static mockups. The showcase is test-only and does not migrate or replace another production screen.

The compact layouts use one shared component tree at GUI scales 1–4. The GUI scale 2 lower view is scrolled so the large field, toggle, HUD configuration row, icon buttons, action card, account row, and status label are visible together.

## Native rendering review

The captures below were re-run in Minecraft 1.21.11 with the Windows JNI library after connecting Maple's shadow primitive and font tokens to the adapter. The title, controls, popups, and dialog all use the live Rust component tree. GUI scales 1–4 use the same logical component layout; GUI scale 4 is captured after scrolling to the lower controls.

| Before: default Minecraft font in the Rust adapter | After: Maple Inter regular/semibold fonts and shadow commands |
| --- | --- |
| ![Earlier GUI scale 1 component capture](screenshots/components-expanded-default-gui1.png) | ![Updated GUI scale 1 capture from Minecraft 1.21.11](screenshots/rendered-maple-font-shadow-gui1.png) |

![Updated Maple component tree at GUI scale 2](screenshots/rendered-maple-font-shadow-gui2.png)

![Updated Maple component tree at GUI scale 3](screenshots/rendered-maple-font-shadow-gui3.png)

![Updated scrolled component tree at GUI scale 4](screenshots/rendered-maple-font-shadow-gui4.png)

![Updated dialog with animated soft shadow and non-overlapping Escape hint](screenshots/rendered-maple-dialog-shadow-gui2.png)

![Updated dropdown popup shadow](screenshots/rendered-maple-dropdown-shadow-gui2.png)

![Updated context menu shadow](screenshots/rendered-maple-context-shadow-gui2.png)

## Catalog and scale coverage

![Component catalog at GUI scale 2, lower section](screenshots/components-expanded-lower-gui2.png)

![Full-height catalog at GUI scale 1](screenshots/components-expanded-default-gui1.png)

![Catalog at GUI scale 3](screenshots/components-expanded-default-gui3.png)

![Scrolled compact catalog at GUI scale 4](screenshots/components-expanded-scrolled-gui4.png)

## Interaction states

![Keyboard focus and selected state](screenshots/components-expanded-keyboard-focus-gui2.png)

![Text input](screenshots/components-expanded-text-entry-gui2.png)

![Open selector](screenshots/components-expanded-dropdown-open-gui2.png)

![Context menu](screenshots/components-expanded-context-menu-gui2.png)

![Tooltip](screenshots/components-expanded-tooltip-gui2.png)

![Dialog actions](screenshots/components-expanded-dialog-gui2.png)
