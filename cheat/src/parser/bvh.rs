use glam::Vec3;
use serde::{Deserialize, Serialize};

const MAX_LEAF_COUNT: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Aabb {
    min: Vec3,
    max: Vec3,
}

impl Aabb {
    pub fn new() -> Self {
        Self {
            min: Vec3::splat(f32::MAX),
            max: Vec3::splat(f32::MIN),
        }
    }

    #[allow(unused)]
    pub fn min(&self) -> &Vec3 {
        &self.min
    }

    #[allow(unused)]
    pub fn max(&self) -> &Vec3 {
        &self.max
    }

    pub fn centroid(&self) -> Vec3 {
        (self.min + self.max) / 2.0
    }

    pub fn from_points(points: &[Vec3]) -> Self {
        let mut aabb = Aabb::new();
        for &p in points {
            aabb.expand(p);
        }
        aabb
    }

    pub fn expand(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }

    pub fn merge(&self, other: &Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    pub fn ray_intersect(&self, origin: Vec3, direction: Vec3, max_t: f32) -> bool {
        let mut near = 0.0f32;
        let mut far = max_t;
        for axis in 0..3 {
            let component = direction[axis];
            if component == 0.0 {
                if origin[axis] < self.min[axis] || origin[axis] > self.max[axis] {
                    return false;
                }
                continue;
            }

            let first = (self.min[axis] - origin[axis]) / component;
            let second = (self.max[axis] - origin[axis]) / component;
            near = near.max(first.min(second));
            far = far.min(first.max(second));
            if near > far {
                return false;
            }
        }
        far >= 0.0 && near <= max_t
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SurfaceMaterial {
    pub penetration_modifier: f32,
    pub damage_modifier: f32,
    pub surface_type: u16,
}

impl Default for SurfaceMaterial {
    fn default() -> Self {
        Self {
            penetration_modifier: 1.0,
            damage_modifier: 0.5,
            surface_type: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Triangle {
    pub v0: Vec3,
    pub v1: Vec3,
    pub v2: Vec3,
    pub material: usize,
    pub shape: usize,
}

impl Triangle {
    pub fn new(v0: Vec3, v1: Vec3, v2: Vec3, material: usize, shape: usize) -> Self {
        Self {
            v0,
            v1,
            v2,
            material,
            shape,
        }
    }

    pub fn aabb(&self) -> Aabb {
        Aabb::from_points(&[self.v0, self.v1, self.v2])
    }

    pub fn centroid(&self) -> Vec3 {
        (self.v0 + self.v1 + self.v2) * (1.0 / 3.0)
    }

    pub fn ray_intersect(&self, origin: Vec3, dir: Vec3) -> Option<(f32, f32, f32)> {
        const EPSILON: f32 = 1e-6;
        let edge1 = self.v1 - self.v0;
        let edge2 = self.v2 - self.v0;
        let h = dir.cross(edge2);
        let a = edge1.dot(h);

        if a > -EPSILON && a < EPSILON {
            return None;
        }

        let f = 1.0 / a;
        let s = origin - self.v0;
        let u = f * s.dot(h);

        if !(0.0..=1.0).contains(&u) {
            return None;
        }

        let q = s.cross(edge1);
        let v = f * dir.dot(q);

        if v < 0.0 || u + v > 1.0 {
            return None;
        }

        let t = f * edge2.dot(q);
        if t > EPSILON { Some((t, u, v)) } else { None }
    }
}

#[repr(C)]
#[derive(Serialize, Deserialize)]
enum BvhNode {
    Branch {
        left: usize,
        right: usize,
        aabb: Aabb,
    },
    Leaf {
        primitives: Vec<usize>,
        aabb: Aabb,
    },
}

#[repr(C)]
#[derive(Serialize, Deserialize)]
pub struct Bvh {
    nodes: Vec<BvhNode>,
    triangles: Vec<Triangle>,
    materials: Vec<SurfaceMaterial>,
    root: Option<usize>,
}

impl Bvh {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            triangles: Vec::new(),
            materials: Vec::new(),
            root: None,
        }
    }

    pub fn set(&mut self, triangles: Vec<Triangle>, materials: Vec<SurfaceMaterial>) {
        self.triangles = triangles;
        self.materials = materials;
    }

    pub fn surface_materials(&self) -> &[SurfaceMaterial] {
        &self.materials
    }

    #[allow(unused)]
    pub fn triangles(&self, position: &Vec3) -> Vec<&Triangle> {
        self.triangles
            .iter()
            .filter(|tri| (tri.centroid() - position).length() < 1000.0)
            .collect()
    }

    #[allow(unused)]
    pub fn aabbs(&self, position: &Vec3) -> Vec<&Aabb> {
        self.nodes
            .iter()
            .filter_map(|node| {
                let aabb = node.aabb();
                if (aabb.centroid() - position).length() < 1000.0 {
                    Some(aabb)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn build(&mut self) {
        if self.triangles.is_empty() {
            self.root = None;
            return;
        }

        let mut primitives: Vec<usize> = (0..self.triangles.len()).collect();
        self.nodes.clear();
        self.root = Some(self.build_recursive(&mut primitives));
    }

    fn build_recursive(&mut self, primitives: &mut [usize]) -> usize {
        if primitives.len() <= MAX_LEAF_COUNT {
            let aabb = primitives.iter().fold(Aabb::new(), |acc, &idx| {
                acc.merge(&self.triangles[idx].aabb())
            });
            return self.create_leaf(primitives, aabb);
        }

        let centroid_bounds = primitives.iter().fold(Aabb::new(), |mut acc, &idx| {
            acc.expand(self.triangles[idx].centroid());
            acc
        });

        let extent = centroid_bounds.max - centroid_bounds.min;
        let axis = if extent.x > extent.y && extent.x > extent.z {
            0
        } else if extent.y > extent.z {
            1
        } else {
            2
        };

        primitives.sort_by(|&a_idx, &b_idx| {
            let a_cent = self.triangles[a_idx].centroid();
            let b_cent = self.triangles[b_idx].centroid();
            a_cent[axis].partial_cmp(&b_cent[axis]).unwrap()
        });

        let mid = primitives.len() / 2;
        let (left_prims, right_prims) = primitives.split_at_mut(mid);

        let left = self.build_recursive(left_prims);
        let right = self.build_recursive(right_prims);

        let left_aabb = self.nodes[left].aabb();
        let right_aabb = self.nodes[right].aabb();
        let aabb = left_aabb.merge(right_aabb);

        self.create_internal(left, right, aabb)
    }

    fn create_leaf(&mut self, primitives: &[usize], aabb: Aabb) -> usize {
        let node = BvhNode::Leaf {
            primitives: primitives.to_vec(),
            aabb,
        };
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    fn create_internal(&mut self, left: usize, right: usize, aabb: Aabb) -> usize {
        let node = BvhNode::Branch { left, right, aabb };
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    pub fn has_line_of_sight(&self, start: Vec3, end: Vec3) -> bool {
        let ray = end - start;
        let distance = ray.length();
        if !distance.is_finite() || distance <= f32::EPSILON {
            return true;
        }
        let direction = ray / distance;
        self.root
            .is_none_or(|root| !self.segment_intersect_node(root, start, direction, distance))
    }

    /// distance to the nearest wall on the segment, in world units
    pub fn first_hit_distance(&self, start: Vec3, end: Vec3) -> Option<f32> {
        let ray = end - start;
        let distance = ray.length();
        if !distance.is_finite() || distance <= f32::EPSILON {
            return None;
        }
        let direction = ray / distance;
        let mut best = None;
        if let Some(root) = self.root {
            self.segment_nearest_hit(root, start, direction, distance, &mut best);
        }
        best
    }

    fn segment_intersect_node(
        &self,
        node_idx: usize,
        origin: Vec3,
        direction: Vec3,
        max_t: f32,
    ) -> bool {
        let node = &self.nodes[node_idx];
        if !node.aabb().ray_intersect(origin, direction, max_t) {
            return false;
        }
        match node {
            BvhNode::Leaf { primitives, .. } => {
                for &idx in primitives {
                    if let Some((t, _, _)) = self.triangles[idx].ray_intersect(origin, direction)
                        && t >= 0.0
                        && t <= max_t
                    {
                        return true;
                    }
                }
                false
            }
            BvhNode::Branch { left, right, .. } => {
                self.segment_intersect_node(*left, origin, direction, max_t)
                    || self.segment_intersect_node(*right, origin, direction, max_t)
            }
        }
    }

    fn segment_nearest_hit(
        &self,
        node_idx: usize,
        origin: Vec3,
        direction: Vec3,
        max_t: f32,
        best: &mut Option<f32>,
    ) {
        let node = &self.nodes[node_idx];
        if !node
            .aabb()
            .ray_intersect(origin, direction, best.unwrap_or(max_t))
        {
            return;
        }
        match node {
            BvhNode::Leaf { primitives, .. } => {
                for &idx in primitives {
                    if let Some((t, _, _)) = self.triangles[idx].ray_intersect(origin, direction)
                        && t >= 0.0
                        && t <= max_t
                        && best.is_none_or(|current| t < current)
                    {
                        *best = Some(t);
                    }
                }
            }
            BvhNode::Branch { left, right, .. } => {
                self.segment_nearest_hit(*left, origin, direction, max_t, best);
                self.segment_nearest_hit(*right, origin, direction, max_t, best);
            }
        }
    }

    #[allow(unused)]
    pub fn triangles_near(&self, position: Vec3, radius: f32) -> Vec<&Triangle> {
        let mut result = Vec::new();
        if let Some(root) = self.root {
            self.collect_triangles_near(root, position, radius, &mut result);
        }
        result
    }

    #[allow(unused)]
    pub fn aabbs_near(&self, position: Vec3, radius: f32) -> Vec<&Aabb> {
        let mut result = Vec::new();
        if let Some(root) = self.root {
            self.collect_aabbs_near(root, position, radius, &mut result);
        }
        result
    }

    #[allow(unused)]
    fn collect_triangles_near<'a>(
        &'a self,
        node_idx: usize,
        position: Vec3,
        radius: f32,
        result: &mut Vec<&'a Triangle>,
    ) {
        let node = &self.nodes[node_idx];
        let aabb = node.aabb();

        if !self.sphere_aabb_intersect(position, radius, aabb) {
            return;
        }

        match node {
            BvhNode::Leaf { primitives, .. } => {
                for &idx in primitives {
                    let tri = &self.triangles[idx];
                    if (tri.centroid() - position).length() <= radius {
                        result.push(tri);
                    }
                }
            }
            BvhNode::Branch { left, right, .. } => {
                self.collect_triangles_near(*left, position, radius, result);
                self.collect_triangles_near(*right, position, radius, result);
            }
        }
    }

    #[allow(unused)]
    fn collect_aabbs_near<'a>(
        &'a self,
        node_idx: usize,
        position: Vec3,
        radius: f32,
        result: &mut Vec<&'a Aabb>,
    ) {
        let node = &self.nodes[node_idx];
        let aabb = node.aabb();

        if !self.sphere_aabb_intersect(position, radius, aabb) {
            return;
        }

        if (aabb.centroid() - position).length() <= radius {
            result.push(aabb);
        }

        if let BvhNode::Branch { left, right, .. } = node {
            self.collect_aabbs_near(*left, position, radius, result);
            self.collect_aabbs_near(*right, position, radius, result);
        }
    }

    #[allow(unused)]
    fn sphere_aabb_intersect(&self, sphere_center: Vec3, sphere_radius: f32, aabb: &Aabb) -> bool {
        let closest_point = sphere_center.clamp(aabb.min, aabb.max);
        let distance_sq = (sphere_center - closest_point).length_squared();
        distance_sq <= sphere_radius * sphere_radius
    }
}

impl BvhNode {
    fn aabb(&self) -> &Aabb {
        match self {
            BvhNode::Branch { aabb, .. } => aabb,
            BvhNode::Leaf { aabb, .. } => aabb,
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::{Bvh, Triangle};

    fn wall(x: f32) -> Triangle {
        Triangle::new(
            Vec3::new(x, -50.0, -50.0),
            Vec3::new(x, 50.0, -50.0),
            Vec3::new(x, 0.0, 50.0),
            0,
            0,
        )
    }

    fn bvh_of(triangles: Vec<Triangle>) -> Bvh {
        let mut bvh = Bvh::new();
        bvh.set(triangles, Vec::new());
        bvh.build();
        bvh
    }

    #[test]
    fn first_hit_distance_is_the_nearest_wall() {
        let bvh = bvh_of(vec![wall(300.0), wall(100.0)]);
        let hit = bvh.first_hit_distance(Vec3::ZERO, Vec3::new(400.0, 0.0, 0.0));
        assert!((hit.expect("phai co vat can") - 100.0).abs() < 0.01);
    }

    #[test]
    fn first_hit_distance_is_none_without_obstacle() {
        let bvh = bvh_of(vec![wall(500.0)]);
        assert_eq!(
            bvh.first_hit_distance(Vec3::ZERO, Vec3::new(400.0, 0.0, 0.0)),
            None
        );
    }

    #[test]
    fn first_hit_distance_agrees_with_line_of_sight() {
        let bvh = bvh_of(vec![wall(100.0)]);
        let end = Vec3::new(400.0, 0.0, 0.0);
        assert!(!bvh.has_line_of_sight(Vec3::ZERO, end));
        assert!((bvh.first_hit_distance(Vec3::ZERO, end).unwrap() - 100.0).abs() < 0.01);
    }

    #[test]
    fn first_hit_distance_is_none_for_degenerate_segment() {
        let bvh = bvh_of(vec![wall(100.0)]);
        assert_eq!(bvh.first_hit_distance(Vec3::ZERO, Vec3::ZERO), None);
    }

    #[test]
    fn first_hit_distance_is_none_for_nan_coordinates() {
        let bvh = bvh_of(vec![wall(100.0)]);
        let nan = Vec3::new(f32::NAN, 0.0, 0.0);
        let end = Vec3::new(400.0, 0.0, 0.0);
        assert_eq!(bvh.first_hit_distance(Vec3::ZERO, nan), None);
        assert_eq!(bvh.first_hit_distance(nan, end), None);
    }

    #[test]
    fn first_hit_distance_ignores_walls_behind_the_target() {
        let bvh = bvh_of(vec![wall(500.0)]);
        let end = Vec3::new(400.0, 0.0, 0.0);
        assert!(bvh.has_line_of_sight(Vec3::ZERO, end));
        assert_eq!(bvh.first_hit_distance(Vec3::ZERO, end), None);
    }

    /// tam giác chéo như "góc tường gần bone": AABB (x 200..1000, y/z cách gốc ±50)
    /// nên lọt qua tầng prune, nhưng mặt phẳng tam giác cắt trục x ở t = 600 > 400
    fn slanted_wall() -> Triangle {
        Triangle::new(
            Vec3::new(1000.0, -50.0, -50.0),
            Vec3::new(1000.0, 50.0, -50.0),
            Vec3::new(200.0, 0.0, 50.0),
            0,
            0,
        )
    }

    #[test]
    fn first_hit_distance_ignores_a_slanted_hit_past_the_target() {
        let end = Vec3::new(400.0, 0.0, 0.0);
        let direction = Vec3::new(1.0, 0.0, 0.0);
        let triangle = slanted_wall();

        // tầng AABB cho qua: đây là điều làm test này khác `ignores_walls_behind_the_target`
        assert!(
            triangle.aabb().ray_intersect(Vec3::ZERO, direction, 400.0),
            "AABB cua tam giac phai giao doan, neu khong test nay vo nghia"
        );
        let hit = triangle
            .ray_intersect(Vec3::ZERO, direction)
            .expect("tam giac phai bi cat");
        assert!(
            (hit.0 - 600.0).abs() < 0.01,
            "diem cat that phai nam sau max_t = 400: {}",
            hit.0
        );

        let bvh = bvh_of(vec![triangle]);
        assert!(bvh.has_line_of_sight(Vec3::ZERO, end));
        assert_eq!(bvh.first_hit_distance(Vec3::ZERO, end), None);
    }
}
