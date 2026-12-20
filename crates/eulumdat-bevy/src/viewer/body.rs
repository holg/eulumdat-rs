//! The luminaire's own 3D body (the L3D model of a GLDF product) in the
//! viewer, in place of the box drawn from the file's dimensions.
//!
//! The host hands over triangles as the Light scene keeps them
//! (`eulumdat_scene::mesh::LuminaireMesh::tris`): the luminaire frame, Y up,
//! light leaving along −Y, the photometric centre at the origin; twelve
//! numbers a triangle (first corner + flags, first edge + colour, second
//! edge + nothing).

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use eulumdat_scene::mesh::{unpack_colour, GpuTri, TRI_LUMINOUS};

use super::ViewerSettings;
use crate::photometric::LuminaireBody;

/// The most triangles a body may have here.
pub const MAX_TRIS: usize = 40_000;

/// The usual housing where a model names no colour (linear).
const HOUSING: [f32; 4] = [0.22, 0.22, 0.24, 1.0];
/// The emitting faces (linear; brighter than white so they read as lit).
const LUMINOUS: [f32; 4] = [3.0, 2.8, 2.4, 1.0];

/// A drawable mesh of the triangles. `None` without any.
pub fn mesh_of(tris: &[GpuTri]) -> Option<Mesh> {
    if tris.is_empty() || tris.len() > MAX_TRIS {
        return None;
    }
    let mut positions = Vec::with_capacity(tris.len() * 3);
    let mut normals = Vec::with_capacity(tris.len() * 3);
    let mut colours = Vec::with_capacity(tris.len() * 3);
    for t in tris {
        let a = Vec3::new(t.v0[0], t.v0[1], t.v0[2]);
        let (e1, e2) = (
            Vec3::new(t.e1[0], t.e1[1], t.e1[2]),
            Vec3::new(t.e2[0], t.e2[1], t.e2[2]),
        );
        let n = e1.cross(e2).normalize_or_zero();
        let colour = if t.v0[3].to_bits() & TRI_LUMINOUS != 0 {
            LUMINOUS
        } else {
            unpack_colour(t.e1[3].to_bits()).map_or(HOUSING, |c| [c.x, c.y, c.z, 1.0])
        };
        for p in [a, a + e1, a + e2] {
            positions.push([p.x, p.y, p.z]);
            normals.push([n.x, n.y, n.z]);
            colours.push(colour);
        }
    }
    let count = positions.len() as u32;
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    mesh.insert_indices(Indices::U32((0..count).collect()));
    Some(mesh)
}

/// Triangles from their numbers (twelve each, little endian `f32`).
pub fn tris_of_bytes(bytes: &[u8]) -> Vec<GpuTri> {
    bytes
        .as_chunks::<48>()
        .0
        .iter()
        .map(|c| {
            let f =
                |i: usize| f32::from_le_bytes([c[4 * i], c[4 * i + 1], c[4 * i + 2], c[4 * i + 3]]);
            GpuTri {
                v0: [f(0), f(1), f(2), f(3)],
                e1: [f(4), f(5), f(6), f(7)],
                e2: [f(8), f(9), f(10), f(11)],
            }
        })
        .collect()
}

/// The numbers of triangles, as [`tris_of_bytes`] reads them.
pub fn bytes_of_tris(tris: &[GpuTri]) -> Vec<u8> {
    let mut out = Vec::with_capacity(tris.len() * 48);
    for t in tris {
        for v in t.v0.iter().chain(&t.e1).chain(&t.e2) {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

/// Draw the luminaire as this body (`None` or no triangles: the box
/// again). The lights are made anew.
pub fn set_body(world: &mut World, tris: Option<&[GpuTri]>) {
    let mesh = tris.and_then(mesh_of);
    world.insert_resource(LuminaireBody { mesh });
    if let Some(mut settings) = world.get_resource_mut::<ViewerSettings>() {
        settings.set_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangles_travel_as_bytes_and_become_a_mesh() {
        let tris = vec![
            GpuTri {
                v0: [0.0, 0.0, 0.0, f32::from_bits(TRI_LUMINOUS)],
                e1: [1.0, 0.0, 0.0, 0.0],
                e2: [0.0, 0.0, 1.0, 0.0],
            },
            GpuTri {
                v0: [0.0, 0.1, 0.0, 0.0],
                e1: [
                    0.0,
                    0.0,
                    1.0,
                    f32::from_bits(eulumdat_scene::mesh::pack_colour([1.0, 0.0, 0.0])),
                ],
                e2: [1.0, 0.0, 0.0, 0.0],
            },
        ];
        let back = tris_of_bytes(&bytes_of_tris(&tris));
        assert_eq!(back.len(), 2);
        assert_eq!(back[1].e1[3].to_bits(), tris[1].e1[3].to_bits());
        let mesh = mesh_of(&back).expect("a mesh");
        assert_eq!(mesh.count_vertices(), 6);
        assert!(mesh_of(&[]).is_none());
    }
}
