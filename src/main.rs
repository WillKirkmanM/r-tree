// --- Constants ---
const MAX_CHILDREN: usize = 4; // Maximum entries per node (M)
const MIN_CHILDREN: usize = 2; // Minimum entries per node (m <= M/2)

// --- Data Structures ---

/// A 2D Point
#[derive(Debug, Clone, Copy, PartialEq)]
struct Point {
    x: f64,
    y: f64,
}

/// A Rectangle defined by min/max coordinates
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rect {
    x_min: f64,
    y_min: f64,
    x_max: f64,
    y_max: f64,
}

impl Rect {
    fn new(x_min: f64, y_min: f64, x_max: f64, y_max: f64) -> Self {
        Rect { x_min, y_min, x_max, y_max }
    }

    /// Check if this rectangle contains a point
    fn contains(&self, p: Point) -> bool {
        p.x >= self.x_min && p.x <= self.x_max &&
        p.y >= self.y_min && p.y <= self.y_max
    }

    /// Check if this rectangle intersects another rectangle
    fn intersects(&self, other: &Rect) -> bool {
        self.x_min <= other.x_max && self.x_max >= other.x_min &&
        self.y_min <= other.y_max && self.y_max >= other.y_min
    }

    /// Calculate the area of the rectangle
    fn area(&self) -> f64 {
        (self.x_max - self.x_min) * (self.y_max - self.y_min)
    }

    /// create a new MBR that includes both rectangles
    fn union(&self, other: &Rect) -> Rect {
        Rect {
            x_min: self.x_min.min(other.x_min),
            y_min: self.y_min.min(other.y_min),
            x_max: self.x_max.max(other.x_max),
            y_max: self.y_max.max(other.y_max),
        }
    }

    /// Create a new MBR that includes the rectangle and a point
    fn expand(&self, p: Point) -> Rect {
        Rect {
            x_min: self.x_min.min(p.x),
            y_min: self.y_min.min(p.y),
            x_max: self.x_max.max(p.x),
            y_max: self.y_max.max(p.y),
        }
    }
}

/// An entry in the RTree.
/// Can be a spatial object (Point) or a child node.
#[derive(Debug, Clone)]
enum NodeData {
    Leaf(Vec<Point>),
    Branch(Vec<(Rect, Box<Node>)>),
}

#[derive(Debug, Clone)]
struct Node {
    mbr: Rect,
    data: NodeData,
}

impl Node {
    fn new_leaf(point: Point) -> Self {
        Node {
            mbr: Rect::new(point.x, point.y, point.x, point.y),
            data: NodeData::Leaf(vec![point]),
        }
    }

    fn is_leaf(&self) -> bool {
        matches!(self.data, NodeData::Leaf(_))
    }
}

// --- The RTree Struct ---

#[derive(Debug)]
pub struct RTree {
    root: Option<Box<Node>>,
}

impl RTree {
    pub fn new() -> Self {
        RTree { root: None }
    }

    /// Insert a point into the RTree
    pub(crate) fn insert(&mut self, p: Point) {
        if let Some(root) = &mut self.root {
            // Helper to handle the recursive split logic
            let split_result = insert_recursive(root, p);
            
            // If the root split, create a new root
            if let Some((new_mbr, new_node)) = split_result {
                let old_root_mbr = root.mbr;
                let old_root = std::mem::replace(root, Box::new(Node {
                    mbr: old_root_mbr.union(&new_mbr), // Placeholder, will be overwritten
                    data: NodeData::Leaf(vec![]), // Placeholder
                }));
                
                let new_root_mbr = old_root_mbr.union(&new_mbr);
                
                *root = Box::new(Node {
                    mbr: new_root_mbr,
                    data: NodeData::Branch(vec![
                        (old_root_mbr, old_root),
                        (new_mbr, new_node)
                    ]),
                });
            }
        } else {
            // Tree is empty, create first leaf
            self.root = Some(Box::new(Node::new_leaf(p)));
        }
    }

    /// Query the tree for points inside a bounding box
    pub(crate) fn search(&self, area: Rect) -> Vec<Point> {
        let mut results = Vec::new();
        if let Some(root) = &self.root {
            search_recursive(root, area, &mut results);
        }
        results
    }
}

// --- Helper Functions ---

fn search_recursive(node: &Node, area: Rect, results: &mut Vec<Point>) {
    if !node.mbr.intersects(&area) {
        return;
    }

    match &node.data {
        NodeData::Leaf(points) => {
            for &p in points {
                if area.contains(p) {
                    results.push(p);
                }
            }
        }
        NodeData::Branch(children) => {
            for (child_mbr, child_node) in children {
                if child_mbr.intersects(&area) {
                    search_recursive(child_node, area, results);
                }
            }
        }
    }
}

/// Returns None if no split occurred, or Some((new_mbr, new_node)) if a split happened.
fn insert_recursive(node: &mut Box<Node>, p: Point) -> Option<(Rect, Box<Node>)> {
    // 1. Expand current node's MBR to include p
    node.mbr = node.mbr.expand(p);

    match &mut node.data {
        NodeData::Leaf(points) => {
            // If leaf, add point
            points.push(p);
            if points.len() > MAX_CHILDREN {
                return split_leaf(node);
            }
        }
        NodeData::Branch(children) => {
            // Choose the best child to insert into (least area expansion)
            let best_idx = choose_subtree(children, p);
            let (child_mbr, child_node) = &mut children[best_idx];
            
            let split_res = insert_recursive(child_node, p);
            
            // Update MBR of the chosen child in the parent list
            *child_mbr = child_node.mbr;

            // Handle split propagation
            if let Some((new_child_mbr, new_child_node)) = split_res {
                children.push((new_child_mbr, new_child_node));
                if children.len() > MAX_CHILDREN {
                    return split_branch(node);
                }
            }
        }
    }
    None
}

/// Find the child index that requires the least expansion to include p
fn choose_subtree(children: &[(Rect, Box<Node>)], p: Point) -> usize {
    let mut best_idx = 0;
    let mut min_expansion = f64::MAX;
    let mut min_area = f64::MAX;

    for (i, (rect, _)) in children.iter().enumerate() {
        let expanded = rect.expand(p);
        let expansion = expanded.area() - rect.area();
        
        if expansion < min_expansion {
            min_expansion = expansion;
            min_area = rect.area();
            best_idx = i;
        } else if (expansion - min_expansion).abs() < f64::EPSILON && rect.area() < min_area {
            // Tie-breaker: choose smaller existing area
            min_area = rect.area();
            best_idx = i;
        }
    }
    best_idx
}

// --- Splitting Logic (Quadratic Split Approximation) ---

fn split_leaf(node: &mut Box<Node>) -> Option<(Rect, Box<Node>)> {
    if let NodeData::Leaf(points) = &mut node.data {
        // Move half elements to new node
        let split_idx = points.len() / 2;
        let new_points = points.split_off(split_idx);
        
        // Recalculate MBRs
        node.mbr = calculate_mbr_points(points);
        let new_mbr = calculate_mbr_points(&new_points);

        let new_node = Box::new(Node {
            mbr: new_mbr,
            data: NodeData::Leaf(new_points),
        });

        Some((new_mbr, new_node))
    } else {
        None
    }
}

fn split_branch(node: &mut Box<Node>) -> Option<(Rect, Box<Node>)> {
    if let NodeData::Branch(children) = &mut node.data {
        let split_idx = children.len() / 2;
        let new_children = children.split_off(split_idx);
        
        // Recalculate MBRs
        node.mbr = calculate_mbr_children(children);
        let new_mbr = calculate_mbr_children(&new_children);

        let new_node = Box::new(Node {
            mbr: new_mbr,
            data: NodeData::Branch(new_children),
        });

        Some((new_mbr, new_node))
    } else {
        None
    }
}

fn calculate_mbr_points(points: &[Point]) -> Rect {
    if points.is_empty() { return Rect::new(0.0,0.0,0.0,0.0); }
    let mut r = Rect::new(points[0].x, points[0].y, points[0].x, points[0].y);
    for p in &points[1..] {
        r = r.expand(*p);
    }
    r
}

fn calculate_mbr_children(children: &[(Rect, Box<Node>)]) -> Rect {
    if children.is_empty() { return Rect::new(0.0,0.0,0.0,0.0); }
    let mut r = children[0].0;
    for (child_mbr, _) in &children[1..] {
        r = r.union(child_mbr);
    }
    r
}

// --- Main Execution ---

fn main() {
    let mut rtree = RTree::new();

    // Insert points
    let points = vec![
        Point { x: 1.0, y: 1.0 },
        Point { x: 2.0, y: 2.0 },
        Point { x: 5.0, y: 5.0 },
        Point { x: 10.0, y: 10.0 },
        Point { x: 11.0, y: 11.0 },
    ];

    for p in points {
        rtree.insert(p);
    }

    // Search Area
    let search_area = Rect::new(0.0, 0.0, 3.0, 3.0);
    let found = rtree.search(search_area);

    println!("Searching in {:?}", search_area);
    println!("Found {} points:", found.len());
    for p in found {
        println!("{:?}", p);
    }
}