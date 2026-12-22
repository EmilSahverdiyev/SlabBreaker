use std::collections::HashMap;
use slab_math::Aabb;

/// Simple uniform 3D grid broadphase for static/dynamic slab lookup.
pub struct SpatialGrid {
    cell_size: f32,
    inv_cell: f32,
    cells: HashMap<(i32, i32, i32), Vec<u32>>,
}

impl SpatialGrid {
    pub fn new(cell_size: f32) -> Self {
        Self {
            cell_size,
            inv_cell: 1.0 / cell_size.max(0.5),
            cells: HashMap::new(),
        }
    }

    pub fn clear(&mut self) {
        for v in self.cells.values_mut() {
            v.clear();
        }
    }

    #[inline]
    fn to_cell(&self, v: f32) -> i32 {
        (v * self.inv_cell).floor() as i32
    }

    pub fn insert(&mut self, id: u32, aabb: Aabb) {
        let x0 = self.to_cell(aabb.min.x);
        let y0 = self.to_cell(aabb.min.y);
        let z0 = self.to_cell(aabb.min.z);
        let x1 = self.to_cell(aabb.max.x);
        let y1 = self.to_cell(aabb.max.y);
        let z1 = self.to_cell(aabb.max.z);
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    self.cells.entry((x, y, z)).or_default().push(id);
                }
            }
        }
    }

    pub fn query_aabb(&self, aabb: Aabb, out: &mut Vec<u32>) {
        out.clear();
        let x0 = self.to_cell(aabb.min.x);
        let y0 = self.to_cell(aabb.min.y);
        let z0 = self.to_cell(aabb.min.z);
        let x1 = self.to_cell(aabb.max.x);
        let y1 = self.to_cell(aabb.max.y);
        let z1 = self.to_cell(aabb.max.z);
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    if let Some(bucket) = self.cells.get(&(x, y, z)) {
                        for &id in bucket {
                            if !out.contains(&id) {
                                out.push(id);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn cell_size(&self) -> f32 {
        self.cell_size
    }
}
