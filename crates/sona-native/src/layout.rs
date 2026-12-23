//! Writes vertices straight into a game's own buffer, in the layout that game uses.

use std::ptr::write_unaligned;

use glam::{Mat4, Vec3};
use sona::instance::Vertex;

/// Byte offsets inside one vertex; -1 leaves an attribute out. Bytes nobody claims become zero.
#[repr(C)]
pub struct Layout {
    pub stride: u32,
    /// Three floats.
    pub position: i32,
    /// Three floats, or four signed bytes with `packed_normal`.
    pub normal: i32,
    pub packed_normal: u32,
    /// Two floats.
    pub uv: i32,
    /// Four-byte values that are the same for every vertex, such as colour and light.
    pub constants: [Constant; 3],
}

#[repr(C)]
pub struct Constant {
    pub offset: i32,
    pub value: u32,
}

impl Layout {
    /// Transforms and writes all vertices. Returns false when they do not fit into `capacity` bytes.
    ///
    /// # Safety
    /// `out` must point to `capacity` writable bytes. It is never read, so it may be a mapped graphics buffer.
    pub unsafe fn write(&self, vertices: &[Vertex], transform: Mat4, out: *mut u8, capacity: usize) -> bool {
        let stride = self.stride as usize;
        let normal_size = if self.packed_normal != 0 { 4 } else { 12 };
        let attributes = [(self.position, 12), (self.normal, normal_size), (self.uv, 8)];
        let constants = self.constants.iter().map(|constant| (constant.offset, 4));
        let fits = attributes.into_iter().chain(constants).all(|(offset, size)| offset + size <= self.stride as i32);
        if !fits || vertices.len() * stride > capacity {
            return false;
        }
        for (i, vertex) in vertices.iter().enumerate() {
            unsafe {
                let start = out.add(i * stride);
                start.write_bytes(0, stride);
                if self.position >= 0 {
                    let position = transform.transform_point3(vertex.position.into());
                    write_unaligned(start.add(self.position as usize).cast(), position.to_array());
                }
                if self.normal >= 0 {
                    let normal = transform.transform_vector3(Vec3::from(vertex.normal)).normalize_or_zero();
                    let target = start.add(self.normal as usize);
                    if self.packed_normal != 0 {
                        let [x, y, z] = normal.to_array().map(|axis| (axis * 127.0) as i8);
                        write_unaligned(target.cast(), [x, y, z, 0]);
                    } else {
                        write_unaligned(target.cast(), normal.to_array());
                    }
                }
                if self.uv >= 0 {
                    write_unaligned(start.add(self.uv as usize).cast(), vertex.uv);
                }
                for constant in self.constants.iter().filter(|constant| constant.offset >= 0) {
                    write_unaligned(start.add(constant.offset as usize).cast(), constant.value);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_minecraft_entity_layout() {
        let constant = |offset, value| Constant { offset, value };
        let layout = Layout {
            stride: 36,
            position: 0,
            normal: 32,
            packed_normal: 1,
            uv: 16,
            constants: [constant(12, 0xFFFF_FFFF), constant(24, 0x000A_0000), constant(28, 0x00F0_00F0)],
        };
        let vertex = Vertex { position: [1.0, 2.0, 3.0], normal: [0.0, 0.0, 1.0], uv: [0.25, 0.75] };
        let mut out = [1u8; 72];
        let moved = Mat4::from_translation(Vec3::X);
        assert!(!unsafe { layout.write(&[vertex; 3], moved, out.as_mut_ptr(), out.len()) });
        assert!(unsafe { layout.write(&[vertex; 2], moved, out.as_mut_ptr(), out.len()) });
        let second = &out[36..];
        let float = |at: usize| f32::from_le_bytes(second[at..at + 4].try_into().unwrap());
        assert_eq!([float(0), float(4), float(8), float(16), float(20)], [2.0, 2.0, 3.0, 0.25, 0.75]);
        assert_eq!(second[12..16], [0xFF; 4]);
        assert_eq!(second[24..36], [0, 0, 10, 0, 0xF0, 0, 0xF0, 0, 0, 0, 127, 0]);
    }
}
