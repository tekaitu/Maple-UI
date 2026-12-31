//! Turns the files of a cosmetic into what a game draws: corners that are ready for one part of the player's body, and one picture.
//!
//! The files come from the network, so sizes are limited and nothing in them can panic. The host keeps the result, moves the
//! parts with the player and draws them. Shapes look as they do in Blockbench, where the player faces north.

mod compiler;
mod model;
mod picture;
mod runtime_package;

pub use compiler::{
    compile_blockbench, load_runtime_model, CompiledRuntimeModel, COMPILER_VERSION,
    RUNTIME_MODEL_FORMAT, RUNTIME_MODEL_VERSION,
};
pub use picture::Picture;
pub use runtime_package::{load_runtime_package, RuntimeAttachment, RuntimeCosmeticPackage};

/// Numbers per corner: x, y, z in blocks from where the [`Bone`] turns, u, v, and the direction the side faces. The axes are those
/// of the game's player model: x to the player's left, y down, z to the back. A side has 4 corners; someone
/// in front of it sees upper right, upper left, lower left, lower right.
pub const CORNER: usize = 8;

/// The part of the body that something is fixed to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Bone {
    Head,
    Body,
    RightArm,
    LeftArm,
    RightLeg,
    LeftLeg,
}

/// How a part moves by itself, around its hinge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Motion {
    Still,
    Cape,
    Pet,
    RightWing,
    LeftWing,
}

/// Sides that move together.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub bone: Bone,
    pub motion: Motion,
    /// Where the part turns, in the same space as its corners.
    pub hinge: [f32; 3],
    /// [`CORNER`] numbers for each corner.
    pub corners: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cosmetic {
    pub parts: Vec<Part>,
    pub picture: Picture,
}

/// Reads a cosmetic. Without a Blockbench `model` it is a cape. A separate `picture` takes the place of the ones inside the model.
/// The `kind`, such as `hats`, says where things belong that the model does not name after a part of the body.
pub fn load(model: Option<&[u8]>, picture: Option<&[u8]>, kind: &str) -> Result<Cosmetic, String> {
    let external = picture.map(Picture::read).transpose()?;
    match model {
        Some(file) => model::read(file, external, kind),
        None => Ok(Cosmetic {
            parts: model::cape(),
            picture: external.ok_or("a cape needs a picture")?,
        }),
    }
}
