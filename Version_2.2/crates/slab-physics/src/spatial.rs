use std::cell::RefCell;
use std::collections::HashMap;
use slab_math::Aabb;

/// Uniform 3D grid broadphase for static/dynamic slab lookup with O(1) stamp deduplication.
pub struct SpatialGrid {
    cell_size: f32,
    inv_cell: f32,
    cells: HashMap<(i32, i32, i32), Vec<u32>>,
    min_cell: [i32; 3],
    max_cell: [i32; 3],
    has_bounds: bool,
    max_id: usize,
    /// O(1) query deduplication stamp table: `(current_stamp, per_id_stamp)`.
    dedup: RefCell<(u32, Vec<u32>)>,
}

impl SpatialGrid {
    pub fn new(cell_size: f32) -> Self {
        Self {
            cell_size,
            inv_cell: 1.0 / cell_size.max(0.5),
            cells: HashMap::new(),
            min_cell: [0; 3],
            max_cell: [0; 3],
            has_bounds: false,
            max_id: 0,
            dedup: RefCell::new((0, Vec::with_capacity(512))),
        }
    }

    pub fn clear(&mut self) {
        for v in self.cells.values_mut() {
            v.clear();
        }
        self.has_bounds = false;
        self.max_id = 0;
    }

    #[inline]
    pub fn to_cell(&self, v: f32) -> i32 {
        (v * self.inv_cell).floor() as i32
    }

    #[inline]
    pub fn cell_size(&self) -> f32 {
        self.cell_size
    }

    #[inline]
    pub fn inv_cell(&self) -> f32 {
        self.inv_cell
    }

    #[inline]
    pub fn cell_bounds(&self) -> Option<([i32; 3], [i32; 3])> {
        if self.has_bounds {
            Some((self.min_cell, self.max_cell))
        } else {
            None
        }
    }

    #[inline]
    pub fn bucket(&self, x: i32, y: i32, z: i32) -> Option<&[u32]> {
        self.cells.get(&(x, y, z)).map(|v| v.as_slice())
    }

    pub fn insert(&mut self, id: u32, aabb: Aabb) {
        let x0 = self.to_cell(aabb.min.x);
        let y0 = self.to_cell(aabb.min.y);
        let z0 = self.to_cell(aabb.min.z);
        let x1 = self.to_cell(aabb.max.x);
        let y1 = self.to_cell(aabb.max.y);
        let z1 = self.to_cell(aabb.max.z);
        if !self.has_bounds {
            self.min_cell = [x0, y0, z0];
            self.max_cell = [x1, y1, z1];
            self.has_bounds = true;
        } else {
            self.min_cell[0] = self.min_cell[0].min(x0);
            self.min_cell[1] = self.min_cell[1].min(y0);
            self.min_cell[2] = self.min_cell[2].min(z0);
            self.max_cell[0] = self.max_cell[0].max(x1);
            self.max_cell[1] = self.max_cell[1].max(y1);
            self.max_cell[2] = self.max_cell[2].max(z1);
        }
        let id_u = id as usize;
        if id_u >= self.max_id {
            self.max_id = id_u + 1;
            let mut dedup = self.dedup.borrow_mut();
            if dedup.1.len() < self.max_id {
                dedup.1.resize(self.max_id, 0);
            }
        }
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    self.cells.entry((x, y, z)).or_default().push(id);
                }
            }
        }
    }

    /// Queries all unique slab IDs overlapping `aabb` using O(1) stamp deduplication (zero `Vec::contains`!).
    pub fn query_aabb(&self, aabb: Aabb, out: &mut Vec<u32>) {
        out.clear();
        if !self.has_bounds {
            return;
        }
        let x0 = self.to_cell(aabb.min.x).max(self.min_cell[0]);
        let y0 = self.to_cell(aabb.min.y).max(self.min_cell[1]);
        let z0 = self.to_cell(aabb.min.z).max(self.min_cell[2]);
        let x1 = self.to_cell(aabb.max.x).min(self.max_cell[0]);
        let y1 = self.to_cell(aabb.max.y).min(self.max_cell[1]);
        let z1 = self.to_cell(aabb.max.z).min(self.max_cell[2]);
        if x0 > x1 || y0 > y1 || z0 > z1 {
            return;
        }

        let mut dedup = self.dedup.borrow_mut();
        let (ref mut stamp, ref mut marks) = *dedup;
        *stamp = stamp.wrapping_add(1);
        if *stamp == 0 {
            marks.fill(0);
            *stamp = 1;
        }
        let cur_stamp = *stamp;
        if marks.len() < self.max_id {
            marks.resize(self.max_id, 0);
        }

        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    if let Some(bucket) = self.cells.get(&(x, y, z)) {
                        for &id in bucket {
                            let idx = id as usize;
                            if idx < marks.len() && marks[idx] != cur_stamp {
                                marks[idx] = cur_stamp;
                                out.push(id);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Runs a visitor over unique slab IDs visited along a 3D DDA traversal, reusing the O(1) stamp table.
    pub fn next_stamp(&self) -> (u32, std::cell::RefMut<'_, (u32, Vec<u32>)>) {
        let mut dedup = self.dedup.borrow_mut();
        dedup.0 = dedup.0.wrapping_add(1);
        if dedup.0 == 0 {
            dedup.1.fill(0);
            dedup.0 = 1;
        }
        if dedup.1.len() < self.max_id {
            dedup.1.resize(self.max_id, 0);
        }
        let s = dedup.0;
        (s, dedup)
    }
}
