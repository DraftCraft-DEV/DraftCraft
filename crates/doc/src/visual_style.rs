//! The visual styles a 3D view is drawn in (VSCURRENT), and a viewport's 3D view as a drawing
//! file keeps it (a VPORT record, [`crate::VportTile::view3d`]).

use draftcraft_geom::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// How a 3D view draws solids (VSCURRENT). The plan view (AutoCAD's 2D Wireframe) is no 3D
/// view at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VisualStyle {
    /// Every edge.
    Wireframe,
    /// The edges a viewer sees; faces hide what is behind them.
    Hidden,
    /// Faces lit in the object's colour.
    Realistic,
    /// Faces in warm and cool tones of the object's colour, with their edges.
    Conceptual,
    /// Faces lit in the object's colour.
    Shaded,
    /// Faces lit in the object's colour, with their edges.
    ShadedWithEdges,
    /// Faces in shades of grey, with their edges.
    ShadesOfGray,
    /// See-through faces with their edges.
    XRay,
}

/// The styles and their names (VSCURRENT's options, lower case, without spaces).
const STYLES: [(VisualStyle, &str, &str); 8] = [
    (VisualStyle::Wireframe, "wireframe", "Wireframe"),
    (VisualStyle::Hidden, "hidden", "Hidden"),
    (VisualStyle::Realistic, "realistic", "Realistic"),
    (VisualStyle::Conceptual, "conceptual", "Conceptual"),
    (VisualStyle::Shaded, "shaded", "Shaded"),
    (VisualStyle::ShadedWithEdges, "shadedwithedges", "Shaded with edges"),
    (VisualStyle::ShadesOfGray, "shadesofgray", "Shades of Gray"),
    (VisualStyle::XRay, "xray", "X-Ray"),
];

impl VisualStyle {
    /// The style's name as VSCURRENT shows it.
    pub fn label(self) -> &'static str {
        STYLES.iter().find(|(s, ..)| *s == self).map_or("", |(_, _, l)| l)
    }
    /// The style's option name (lower case, no spaces).
    pub fn name(self) -> &'static str {
        STYLES.iter().find(|(s, ..)| *s == self).map_or("", |(_, n, _)| n)
    }
    /// The style named `s` (case, spaces, dashes and the AutoCAD "3d" prefix of 3D Wireframe
    /// ignored).
    pub fn parse(s: &str) -> Option<VisualStyle> {
        let key: String = s.chars().filter(|c| !matches!(c, ' ' | '-' | '_')).collect::<String>().to_ascii_lowercase();
        let key = key.strip_prefix("3d").unwrap_or(&key);
        STYLES.iter().find(|(_, n, _)| *n == key).map(|(s, ..)| *s)
    }
    /// The option names, for prompts and parameter docs.
    pub fn names() -> impl Iterator<Item = &'static str> {
        STYLES.iter().map(|(_, n, _)| *n)
    }
    /// Faces are filled (every style but Wireframe).
    pub fn fills(self) -> bool {
        self != VisualStyle::Wireframe
    }
    /// Faces are lit (shaded) rather than filled with the background.
    pub fn shades(self) -> bool {
        !matches!(self, VisualStyle::Wireframe | VisualStyle::Hidden)
    }
    /// Edges are drawn.
    pub fn edges(self) -> bool {
        !matches!(self, VisualStyle::Realistic | VisualStyle::Shaded)
    }
    /// The render mode of a VPORT record (DXF group 281) closest to the style: 1 wireframe,
    /// 2 hidden line, 4 shaded, 6 shaded with edges.
    pub fn render_mode(self) -> i64 {
        match self {
            VisualStyle::Wireframe => 1,
            VisualStyle::Hidden => 2,
            VisualStyle::Realistic | VisualStyle::Shaded => 4,
            VisualStyle::Conceptual | VisualStyle::ShadedWithEdges | VisualStyle::ShadesOfGray | VisualStyle::XRay => 6,
        }
    }
    /// The style a VPORT record's render mode (DXF group 281) shows: 2 hidden line, 3 and 4
    /// shaded, 5 and 6 shaded with edges, anything else wireframe.
    pub fn from_render_mode(mode: i64) -> VisualStyle {
        match mode {
            2 => VisualStyle::Hidden,
            3 | 4 => VisualStyle::Shaded,
            5 | 6 => VisualStyle::ShadedWithEdges,
            _ => VisualStyle::Wireframe,
        }
    }
}

/// A viewport's 3D view as a VPORT record keeps it (DXF Reference, VPORT): the view looks from
/// `target + direction` toward `target`, and its display coordinates have their origin at the
/// target, their Z along `direction` and their X and Y from the arbitrary axis algorithm, turned
/// by `twist`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TileView3d {
    /// From the target toward the viewer (group 16). A perspective view's camera is this far
    /// from the target.
    pub direction: Vec3,
    /// The point the view looks at (group 17).
    pub target: Vec3,
    /// The middle of the view in display coordinates (group 12).
    pub center: Vec2,
    /// How much the view shows, top to bottom (group 40).
    pub height: f64,
    /// The view's twist (radians, counterclockwise; group 51 in degrees).
    pub twist: f64,
    /// The lens length in millimetres (group 42).
    pub lens: f64,
    /// Seen in perspective (group 71, bit 1).
    pub perspective: bool,
    /// The visual style (group 281 holds the closest render mode; DraftCraft's xdata its name).
    pub style: VisualStyle,
}

impl TileView3d {
    /// Every value finite, the direction a direction and the height positive.
    pub fn usable(&self) -> bool {
        self.direction.is_finite()
            && self.direction.len() > 1e-12
            && self.target.is_finite()
            && self.center.is_finite()
            && self.height.is_finite()
            && self.height > 0.0
            && self.twist.is_finite()
            && self.lens.is_finite()
    }
    /// A plan view: looking straight down the drawing's Z, in parallel projection (what a VPORT
    /// record of a 2D drawing holds).
    pub fn is_plan(direction: Vec3, perspective: bool) -> bool {
        let n = direction.normalized();
        !perspective && (!n.is_finite() || n.len() < 0.5 || (n.x.abs() < 1e-9 && n.y.abs() < 1e-9 && n.z > 0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_has_a_render_mode_that_reads_back_close() {
        for (s, n, _) in STYLES {
            assert_eq!(VisualStyle::parse(n), Some(s));
            let back = VisualStyle::from_render_mode(s.render_mode());
            assert_eq!(back.fills(), s.fills(), "{n}");
            assert_eq!(back.edges(), s.edges(), "{n}");
        }
        assert_eq!(VisualStyle::from_render_mode(-7), VisualStyle::Wireframe);
        assert_eq!(VisualStyle::from_render_mode(i64::MAX), VisualStyle::Wireframe);
    }

    #[test]
    fn a_view_down_z_is_a_plan_view() {
        assert!(TileView3d::is_plan(Vec3::Z, false));
        assert!(TileView3d::is_plan(Vec3::ZERO, false));
        assert!(TileView3d::is_plan(Vec3::new(f64::NAN, 0.0, 1.0), false));
        assert!(!TileView3d::is_plan(Vec3::Z, true));
        assert!(!TileView3d::is_plan(Vec3::new(1.0, -1.0, 1.0), false));
        assert!(!TileView3d::is_plan(Vec3::new(0.0, 0.0, -1.0), false));
    }
}
