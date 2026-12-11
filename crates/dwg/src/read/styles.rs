//! The style objects the model keeps as their DXF groups
//! ([`Groups`]): visual styles, materials, table styles, multileader,
//! section and detail view styles, and dimension associations, to and from
//! their DWG records (R2013 and later).
//!
//! The spec documents MLEADERSTYLE and TABLESTYLE; for the others the
//! layouts come from AutoCAD's own files, each record of the MI-201 corpus
//! read field by field against the DXF AutoCAD wrote of the same drawing
//! (black-box, as `PROVENANCE.md` records). Most follow their DXF groups in
//! order; where AutoCAD stores a field elsewhere in the record, or keeps a
//! DXF group out of the DWG (the property counts and group numbers DXF
//! adds), the layout says so. A record that does not fit its layout is
//! reported, and the object stays as its original bytes or is left out.

use super::streams::Streams;
use super::version::DwgVersion as V;
use crate::compose::{FieldRef as Ref, ObjW};
use crate::read::error::{Error, Result};
use crate::read::geom::Vec3;
use crate::read::model::{Drawing, Groups, Handle, ObjectKind, XrValue};

/// How a value is stored in the DWG record.
#[derive(Clone, Copy, Debug, PartialEq)]
enum D {
    B,
    Bs,
    Bl,
    Bd,
    Rc,
    Tv,
    /// TV that AutoCAD ends with a zero byte, when not empty, up to 2004 (8-bit text); read
    /// like `Tv`.
    Tz,
    /// A handle with the given reference code.
    H(u8),
    /// CmColor: DXF 62 (the colour index), 420 (true colour) when set.
    Cmc,
    /// CmColor that AutoCAD's DXF before 2004 leaves out, the index it then has.
    CmcOr(i16),
    /// CmColor whose DXF group holds the method word itself.
    Word,
    /// 2RD: a 2D point, one DXF point group.
    Rd2,
}

/// One DXF group of a record, in DXF order.
#[derive(Clone, Debug)]
enum G {
    /// Subclass marker (DXF only).
    M(&'static str),
    /// A value stored in both forms.
    V(u16, D),
    /// A group only DXF has, with the value AutoCAD writes there.
    X(u16, i64),
    /// A handle DXF leaves out when it is null.
    OptH(u16),
    /// A whole number or flag at the end of a record that DXF in the
    /// reference's older layout leaves out, and the value it has then.
    Tail(u16, D, i64),
    /// A count and that many values: DXF count group, item group.
    Rep(u16, D, u16, D),
}

/// A step of the DWG record, in DWG order.
#[derive(Clone, Copy, Debug)]
enum W {
    /// The value of DXF group number `n` of the layout.
    I(usize),
    /// A value only DWG has.
    K(D, i64),
}

struct Layout {
    dxf: Vec<G>,
    dwg: Vec<W>,
}

/// The layout of a type in files of version `ver`, or `None` for types handled by code below.
fn layout(kind: &str, ver: V) -> Option<Layout> {
    let mut l = laid_out(kind, ver)?;
    // AutoCAD ends each text of the types that came after 2004 with a zero byte in the 8-bit
    // files it saves them in.
    let view_style = matches!(kind, "ACDBSECTIONVIEWSTYLE" | "ACDBDETAILVIEWSTYLE");
    if view_style || matches!(kind, "VISUALSTYLE" | "MATERIAL") {
        for g in &mut l.dxf {
            match g {
                G::V(_, d @ D::Tv) | G::Rep(_, _, _, d @ D::Tv) => *d = D::Tz,
                // The view styles' colours, which AutoCAD's DXF gives from 2004: ByLayer but
                // the ones laid out with another index.
                G::V(_, d @ D::Cmc) if view_style => *d = D::CmcOr(256),
                _ => {}
            }
        }
    }
    Some(l)
}

fn laid_out(kind: &str, ver: V) -> Option<Layout> {
    use D::*;
    use G::*;
    Some(match kind {
        // The objects raster images use (§20.4.81, §20.4.82, §20.4.91,
        // checked against the specification text). They keep the DXF
        // groups' order, except that IMAGEDEF's record puts the path after
        // the image size and the pixel size last.
        "IMAGEDEF" => Layout {
            dxf: vec![M("AcDbRasterImageDef"), V(90, Bl), V(1, Tv), V(10, Rd2), V(11, Rd2), V(280, B), V(281, Rc)],
            dwg: vec![W::I(1), W::I(3), W::I(2), W::I(5), W::I(6), W::I(4)],
        },
        "IMAGEDEF_REACTOR" => Layout { dxf: vec![M("AcDbRasterImageDefReactor"), V(90, Bl)], dwg: vec![W::I(1)] },
        "RASTERVARIABLES" => {
            Layout { dxf: vec![M("AcDbRasterVariables"), V(90, Bl), V(70, Bs), V(71, Bs), V(72, Bs)], dwg: vec![W::I(1), W::I(2), W::I(3), W::I(4)] }
        }
        // The sun (DXF Reference, SUN): its record holds the DXF groups in their order, as
        // AutoCAD's files from 2000 to 2018 show (each read ends where the record does, and its
        // values are those of AutoCAD's DXF of the same sun).
        "SUN" => {
            let dxf = vec![
                M("AcDbSun"),
                V(90, Bl),
                V(290, B),
                V(63, Cmc),
                V(40, Bd),
                V(291, B),
                V(91, Bl),
                V(92, Bl),
                V(292, B),
                V(70, Bs),
                V(71, Bs),
                V(280, Rc),
            ];
            let dwg = (1..dxf.len()).map(W::I).collect();
            Layout { dxf, dwg }
        }
        // A render preset (DXF Reference, RAPIDRTRENDERSETTINGS), in the order AutoCAD's DXF
        // writes it, which its 2013 and 2018 records hold too: the reference's "predefined" flag
        // (290) comes last, after the RapidRT part.
        "RAPIDRTRENDERSETTINGS" => {
            let dxf = vec![
                M("AcDbRenderSettings"),
                V(90, Bl),
                V(1, Tv),
                V(290, B),
                V(290, B),
                V(290, B),
                V(290, B),
                V(1, Tv),
                V(1, Tv),
                V(90, Bl),
                M("AcDbRapidRTRenderSettings"),
                V(90, Bl),
                V(70, Bs),
                V(90, Bl),
                V(90, Bl),
                V(70, Bs),
                V(70, Bs),
                V(40, Bd),
                V(40, Bd),
                V(290, B),
            ];
            let dwg = (1..dxf.len()).filter(|&i| i != 10).map(W::I).collect();
            Layout { dxf, dwg }
        }
        // A page setup: the plot settings part of a layout (§20.4.84), its groups in the DXF
        // Reference's order. The plot view is a name in DXF and, from 2004, a handle in DWG
        // ([`decode`] names it); 2004 added the shade plot settings, 2007 the shade plot
        // object (333).
        "PLOTSETTINGS" => {
            let r2004 = ver >= super::version::DwgVersion::R2004;
            let mut dxf = vec![
                M("AcDbPlotSettings"),
                V(1, Tv),
                V(2, Tv),
                V(4, Tv),
                V(6, if r2004 { H(5) } else { Tv }),
                V(40, Bd),
                V(41, Bd),
                V(42, Bd),
                V(43, Bd),
                V(44, Bd),
                V(45, Bd),
                V(46, Bd),
                V(47, Bd),
                V(48, Bd),
                V(49, Bd),
                V(140, Bd),
                V(141, Bd),
                V(142, Bd),
                V(143, Bd),
                V(70, Bs),
                V(72, Bs),
                V(73, Bs),
                V(74, Bs),
                V(7, Tv),
                V(75, Bs),
                V(147, Bd),
            ];
            if r2004 {
                dxf.extend([V(76, Bs), V(77, Bs), V(78, Bs)]);
            }
            dxf.extend([V(148, Bd), V(149, Bd)]);
            if ver >= super::version::DwgVersion::R2007 {
                dxf.push(OptH(333));
            }
            let at = |code: u16| dxf.iter().position(|g| matches!(g, V(c, _) | OptH(c) if *c == code)).unwrap_or(0);
            let mut dwg: Vec<W> = [1, 2, 70, 40, 41, 42, 43, 44, 45, 4, 46, 47, 72, 73, 74, 48, 49, 140, 141].iter().map(|c| W::I(at(*c))).collect();
            if !r2004 {
                dwg.push(W::I(at(6)));
            }
            dwg.extend([142, 143, 7, 75, 147, 148, 149].iter().map(|c| W::I(at(*c))));
            if r2004 {
                dwg.extend([76, 77, 78, 6].iter().map(|c| W::I(at(*c))));
            }
            if ver >= super::version::DwgVersion::R2007 {
                dwg.push(W::I(at(333)));
            }
            Layout { dxf, dwg }
        }
        // The visual style AutoCAD files before 2010, its DXF groups in AutoCAD's order. DXF
        // adds a colour (62, always 5) and, before 2007, a real (45) the record doesn't hold;
        // the record keeps the edge count (175) after the other flags and DXF's real 44 as a
        // whole number.
        "VISUALSTYLE" if ver < super::version::DwgVersion::R2010 => {
            let r2007 = ver >= super::version::DwgVersion::R2007;
            let dxf = vec![
                M("AcDbVisualStyle"),
                V(2, Tz),
                V(70, Bl),
                V(71, Bl),
                V(72, Bl),
                V(73, Bl),
                V(90, Bl),
                V(40, Bd),
                V(41, Bd),
                X(62, 5),
                V(63, Cmc),
                V(74, Bl),
                V(91, Bl),
                V(64, Cmc),
                V(65, Cmc),
                V(75, Bl),
                V(175, Bs),
                V(42, Bd),
                V(92, Bl),
                V(66, Cmc),
                V(43, Bd),
                V(76, Bs),
                V(77, Bs),
                V(78, Bl),
                V(67, Cmc),
                V(79, Bs),
                V(170, Rc),
                V(171, Bs),
                V(290, B),
                V(174, Bs),
                V(93, Bl),
                V(44, Bl),
                V(173, Bl),
                V(291, B),
                if r2007 { V(45, Bd) } else { X(45, 0) },
            ];
            let mut dwg: Vec<W> =
                [1, 2, 3, 4, 5, 7, 8, 10, 6, 11, 12, 13, 14, 15, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 16, 30, 31, 32]
                    .into_iter()
                    .map(W::I)
                    .collect();
            if r2007 {
                dwg.push(W::I(34));
            }
            dwg.push(W::I(33));
            Layout { dxf, dwg }
        }
        // AutoCAD 2010's visual style: the first 28 of the later properties, each under a DXF
        // code of its own (the later records number them all 90, 40, 62 or 290 by kind).
        "VISUALSTYLE" if ver < super::version::DwgVersion::R2013 => {
            let mut dxf = vec![M("AcDbVisualStyle"), V(2, Tv), V(70, Bs), V(177, Bs), V(291, B)];
            for (code, kind) in VISUALSTYLE_2010.iter().zip(VISUALSTYLE_PROPERTIES) {
                let d = match kind {
                    90 => Bl,
                    40 => Bd,
                    62 => Cmc,
                    _ => B,
                };
                dxf.push(V(*code, d));
                dxf.push(V(176, Bs));
            }
            let dwg = (1..dxf.len()).map(W::I).collect();
            Layout { dxf, dwg }
        }
        "VISUALSTYLE" => {
            let mut dxf = vec![M("AcDbVisualStyle"), V(2, Tv), V(70, Bs), X(177, 3), V(291, B), X(70, 58)];
            for code in VISUALSTYLE_PROPERTIES {
                let d = match code {
                    90 => Bl,
                    40 => Bd,
                    62 => Cmc,
                    290 => B,
                    _ => Tv,
                };
                dxf.push(V(code, d));
                dxf.push(V(176, Bs));
            }
            // DXF 177 is 3 where the DWG record holds 2.
            let mut dwg = vec![W::I(1), W::I(2), W::K(Bs, 2), W::I(4)];
            dwg.extend((6..dxf.len()).map(W::I));
            Layout { dxf, dwg }
        }
        "MLEADERSTYLE" => {
            let dxf = vec![
                M("AcDbMLeaderStyle"),
                V(179, Bs),
                V(170, Bs),
                V(171, Bs),
                V(172, Bs),
                V(90, Bl),
                V(40, Bd),
                V(41, Bd),
                V(173, Bs),
                V(91, Word),
                OptH(340),
                V(92, Bl),
                V(290, B),
                V(42, Bd),
                V(291, B),
                V(43, Bd),
                V(3, Tv),
                OptH(341),
                V(44, Bd),
                V(300, Tv),
                OptH(342),
                V(174, Bs),
                V(178, Bs),
                V(175, Bs),
                V(176, Bs),
                V(93, Word),
                V(45, Bd),
                V(292, B),
                V(297, B),
                V(46, Bd),
                OptH(343),
                V(94, Word),
                V(47, Bd),
                V(49, Bd),
                V(140, Bd),
                V(293, B),
                V(141, Bd),
                V(294, B),
                V(177, Bs),
                V(142, Bd),
                V(295, B),
                V(296, B),
                V(143, Bd),
                V(271, Bs),
                V(272, Bs),
                V(273, Bs),
                Tail(298, B, 0),
            ];
            // The spec's order: 273 before 272.
            let mut dwg: Vec<W> = (1..dxf.len()).map(W::I).collect();
            let (a, b) = (dwg.len() - 3, dwg.len() - 2);
            dwg.swap(a, b);
            Layout { dxf, dwg }
        }
        "ACDBSECTIONVIEWSTYLE" => {
            let mut dxf = model_doc_view(ver);
            let base = dxf.len();
            dxf.extend([
                M("AcDbSectionViewStyle"),
                V(70, Bs),           // 1
                X(71, 0),            // 2
                V(90, Bl),           // 3
                X(71, 1),            // 4
                V(340, H(5)),        // 5
                V(62, Cmc),          // 6
                V(40, Bd),           // 7
                V(340, H(5)),        // 8
                V(340, H(5)),        // 9
                V(62, Cmc),          // 10
                V(40, Bd),           // 11
                V(300, Tv),          // 12
                V(40, Bd),           // 13
                V(90, Bl),           // 14
                V(40, Bd),           // 15
                V(90, Bl),           // 16
                X(71, 2),            // 17
                V(340, H(5)),        // 18
                V(90, Bl),           // 19
                V(62, Cmc),          // 20
                V(340, H(5)),        // 21
                V(90, Bl),           // 22
                V(62, Cmc),          // 23
                V(40, Bd),           // 24
                V(40, Bd),           // 25
                V(40, Bd),           // 26
                X(71, 3),            // 27
                V(340, H(5)),        // 28
                V(62, Cmc),          // 29
                V(40, Bd),           // 30
                V(90, Bl),           // 31
                V(40, Bd),           // 32
                V(90, Bl),           // 33
                V(300, Tv),          // 34
                X(71, 4),            // 35
                V(62, Cmc),          // 36
                V(62, CmcOr(257)),   // 37
                V(300, Tv),          // 38
                V(40, Bd),           // 39
                V(90, Bl),           // 40
                V(290, B),           // 41
                V(290, B),           // 42
                Rep(90, Bl, 40, Bd), // 43
            ]);
            // AutoCAD stores the fields DXF lists at 14–16 and 25 near the
            // end, before the angle list.
            let order = [
                1, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 18, 19, 20, 21, 22, 23, 24, 26, 28, 29, 30, 31, 32, 33, 34, 36, 37, 38, 39, 40, 41, 42, 14, 15,
                16, 25, 43,
            ];
            let mut dwg: Vec<W> = (1..base).map(W::I).collect();
            dwg.extend(order.iter().map(|i| W::I(base + i)));
            Layout { dxf, dwg }
        }
        "ACDBDETAILVIEWSTYLE" => {
            let mut dxf = model_doc_view(ver);
            let base = dxf.len();
            dxf.extend([
                M("AcDbDetailViewStyle"),
                V(70, Bs),    // 1
                X(71, 0),     // 2
                V(90, Bl),    // 3
                X(71, 1),     // 4
                V(340, H(5)), // 5
                V(62, Cmc),   // 6
                V(40, Bd),    // 7
                V(340, H(5)), // 8
                V(62, Cmc),   // 9
                V(40, Bd),    // 10
                V(300, Tv),   // 11
                V(40, Bd),    // 12
                V(280, Rc),   // 13
                X(71, 2),     // 14
                V(340, H(5)), // 15
                V(90, Bl),    // 16
                V(62, Cmc),   // 17
                X(71, 3),     // 18
                V(340, H(5)), // 19
                V(62, Cmc),   // 20
                V(40, Bd),    // 21
                V(90, Bl),    // 22
                V(40, Bd),    // 23
                V(90, Bl),    // 24
                V(300, Tv),   // 25
                X(71, 4),     // 26
                V(340, H(5)), // 27
                V(90, Bl),    // 28
                V(62, Cmc),   // 29
                V(340, H(5)), // 30
                V(90, Bl),    // 31
                V(62, Cmc),   // 32
                V(280, Rc),   // 33
            ]);
            let order = [1, 3, 5, 6, 7, 8, 11, 12, 13, 9, 10, 15, 16, 17, 19, 20, 21, 22, 23, 24, 25, 27, 28, 29, 30, 31, 32, 33];
            let mut dwg: Vec<W> = (1..base).map(W::I).collect();
            dwg.extend(order.iter().map(|i| W::I(base + i)));
            Layout { dxf, dwg }
        }
        _ => return None,
    })
}

/// The part section and detail view styles share. The text and number after the flag came with
/// AutoCAD 2018.
fn model_doc_view(ver: V) -> Vec<G> {
    use D::*;
    use G::*;
    let mut dxf = vec![M("AcDbModelDocViewStyle"), V(70, Bs), V(3, Tv), V(290, B)];
    if ver >= super::version::DwgVersion::R2018 {
        dxf.extend([V(300, Tv), V(90, Bl)]);
    }
    dxf
}

/// The value kind of each of a visual style's 58 properties, by DXF code
/// (the same in all 24 of AutoCAD's default styles); each is followed by
/// its flag (176).
const VISUALSTYLE_PROPERTIES: [u16; 58] = [
    90, 90, 90, 90, 40, 40, 62, 90, 90, 62, 62, 90, 90, 40, 90, 62, 40, 90, 90, 90, 62, 90, 90, 90, 290, 90, 40, 90, 290, 290, 290, 290, 290, 290,
    290, 290, 290, 90, 40, 40, 90, 62, 90, 90, 62, 290, 90, 90, 90, 290, 90, 62, 40, 90, 1, 290, 40, 40,
];

/// The DXF codes of AutoCAD 2010's visual style properties, the first 28 of
/// [`VISUALSTYLE_PROPERTIES`] in order.
const VISUALSTYLE_2010: [u16; 28] =
    [71, 72, 73, 90, 40, 41, 63, 74, 91, 64, 65, 75, 175, 42, 92, 66, 43, 76, 77, 78, 67, 79, 170, 171, 290, 93, 44, 173];

// ---------------------------------------------------------------------------
// Visual styles across versions
// ---------------------------------------------------------------------------

/// How a visual style's DXF groups are laid out: before 2010 (the properties under codes of
/// their own, with a few more groups), AutoCAD 2010 (28 properties, each followed by its
/// operation, 176) and from 2013 (58 properties numbered by kind, each with its operation).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum VisualGrouping {
    Legacy,
    R2010,
    R2013,
}

impl VisualGrouping {
    fn of(ver: V) -> Self {
        if ver < V::R2010 {
            VisualGrouping::Legacy
        } else if ver < V::R2013 {
            VisualGrouping::R2010
        } else {
            VisualGrouping::R2013
        }
    }
}

/// One visual style property: its value, the true colour after a colour, and its operation.
#[derive(Clone, Debug)]
struct VisualProp {
    value: Val,
    rgb: Option<Val>,
    op: i64,
}

/// The visual style types that change one property of the style below them (edge colour,
/// jitter, overhang off): their properties are left as they are (operation 0) but the edge
/// modifiers, which they set (operation 2).
fn edits_one_property(kind: i64) -> bool {
    (20..=22).contains(&kind)
}

/// The operation of property `i` of a style of type `kind` read from a file whose records have
/// none: what AutoCAD gives each property of its own styles.
fn default_op(kind: i64, i: usize) -> i64 {
    if edits_one_property(kind) {
        match i {
            14 => 2,
            28..=36 | 45 | 49 | 55 => 1,
            _ => 0,
        }
    } else {
        match i {
            51 | 52 => 0,
            _ => 1,
        }
    }
}

/// Property `i` (28 to 57: the ones only the 2013 record holds) of a style of type `kind`, as
/// AutoCAD sets it in its own styles.
fn default_prop(kind: i64, i: usize) -> VisualProp {
    let wireframe_2d = kind == 4;
    let (value, rgb) = match i {
        28 => (Val::Int(wireframe_2d as i64), None),
        29 => (Val::Int(1), None),
        30 => (Val::Int(!wireframe_2d as i64), None),
        37 | 42 | 46 | 47 | 48 | 50 => (Val::Int(50), None),
        38 => (Val::Real(0.0), None),
        39 | 52 | 56 | 57 => (Val::Real(1.0), None),
        41 => (Val::Int(18), Some(Val::Int(0))),
        43 => (Val::Int(3), None),
        44 => (Val::Int(5), Some(Val::Int(255))),
        51 => (Val::Int(256), None),
        53 => (Val::Int(2), None),
        54 => (Val::Str("strokes_ogs.tif".to_string()), None),
        _ => (Val::Int(0), None),
    };
    VisualProp { value, rgb, op: default_op(kind, i) }
}

/// A 2010 visual style's groups without the colour 62 (5) some programs' 2010 DXF (not
/// AutoCAD's) keep before the edge colour (63), as in the layout before 2010: left out, the
/// rest is AutoCAD's 2010 layout. `None` when there is none.
fn without_stray_colour(items: &[(u16, XrValue)]) -> Option<Vec<(u16, XrValue)>> {
    let code_at = |i: usize| items.get(i).map(|x| x.0);
    if code_at(3) != Some(177) || code_at(5) == Some(70) {
        return None;
    }
    let stray = |i: usize| i >= 5 && code_at(i) == Some(62) && code_at(i + 1) == Some(63);
    (0..items.len()).any(stray).then(|| items.iter().enumerate().filter(|(i, _)| !stray(*i)).map(|(_, x)| x.clone()).collect())
}

/// A visual style's groups laid out for files of version `ver`, when they are laid out for
/// another version: `None` when they already fit or aren't a visual style's.
fn regroup_visual_style(items: &[(u16, XrValue)], ver: V) -> Option<Vec<(u16, XrValue)>> {
    let code_at = |i: usize| items.get(i).map(|x| x.0);
    let value_at = |i: usize| items.get(i).map(|x| from_xr(&x.1));
    if code_at(0) != Some(100) || code_at(1) != Some(2) || code_at(2) != Some(70) {
        return None;
    }
    let from = match code_at(3) {
        Some(71) => VisualGrouping::Legacy,
        Some(177) if code_at(5) == Some(70) => VisualGrouping::R2013,
        Some(177) => VisualGrouping::R2010,
        _ => return None,
    };
    let to = VisualGrouping::of(ver);
    if from == to {
        return None;
    }
    let name = value_at(1)?;
    let kind = match value_at(2)? {
        Val::Int(k) => k,
        _ => return None,
    };
    let is_rgb = |code: u16| (420..=427).contains(&code);
    let (internal, mut props) = match from {
        VisualGrouping::Legacy => {
            // Each property under its own code, true colours after their colours.
            let mut by_code: Vec<(u16, Val, Option<Val>)> = Vec::new();
            for (code, v) in items.get(3..)? {
                if is_rgb(*code) {
                    if let Some(last) = by_code.last_mut() {
                        last.2 = Some(from_xr(v));
                    }
                } else {
                    by_code.push((*code, from_xr(v), None));
                }
            }
            let find = |code: u16| by_code.iter().find(|x| x.0 == code);
            let mut props = Vec::with_capacity(VISUALSTYLE_PROPERTIES.len());
            for (i, code) in VISUALSTYLE_2010.iter().enumerate() {
                let (_, value, rgb) = find(*code)?;
                // Opacity and specular are negative while switched off.
                let value = match (i, value) {
                    (4 | 5, Val::Real(f)) => Val::Real(f.abs()),
                    (_, v) => v.clone(),
                };
                props.push(VisualProp { value, rgb: rgb.clone(), op: default_op(kind, i) });
            }
            (find(291)?.1.clone(), props)
        }
        VisualGrouping::R2010 | VisualGrouping::R2013 => {
            let (count, mut at) = if from == VisualGrouping::R2013 { (VISUALSTYLE_PROPERTIES.len(), 6) } else { (VISUALSTYLE_2010.len(), 5) };
            let internal = value_at(4)?;
            let mut props = Vec::with_capacity(VISUALSTYLE_PROPERTIES.len());
            for _ in 0..count {
                let value = value_at(at)?;
                at += 1;
                let rgb = match code_at(at) {
                    Some(c) if is_rgb(c) => {
                        at += 1;
                        value_at(at - 1)
                    }
                    _ => None,
                };
                if code_at(at) != Some(176) {
                    return None;
                }
                let op = match value_at(at)? {
                    Val::Int(op) => op,
                    _ => return None,
                };
                at += 1;
                props.push(VisualProp { value, rgb, op });
            }
            (internal, props)
        }
    };
    while props.len() < VISUALSTYLE_PROPERTIES.len() {
        props.push(default_prop(kind, props.len()));
    }
    let mut out = vec![(100, XrValue::Str("AcDbVisualStyle".to_string())), (2, xr(2, &name)), (70, xr(70, &Val::Int(kind)))];
    let push = |out: &mut Vec<(u16, XrValue)>, code: u16, p: &VisualProp, true_color: u16| {
        out.push((code, xr(code, &p.value)));
        if let Some(rgb) = &p.rgb {
            out.push((true_color, xr(true_color, rgb)));
        }
    };
    match to {
        VisualGrouping::Legacy => {
            let modifiers = match props.get(3).map(|p| &p.value) {
                Some(Val::Int(m)) => *m,
                _ => 0,
            };
            for (i, code) in VISUALSTYLE_2010.iter().enumerate() {
                let p = props.get(i)?;
                let on = match i {
                    4 => modifiers & 1 != 0,
                    5 => modifiers & 2 != 0,
                    _ => true,
                };
                let p = match (&p.value, on) {
                    (Val::Real(f), false) => VisualProp { value: Val::Real(-f.abs()), ..p.clone() },
                    _ => p.clone(),
                };
                if *code == 63 {
                    out.push((62, xr(62, &Val::Int(5))));
                }
                if *code == 93 {
                    out.push((174, xr(174, &Val::Int(0))));
                }
                push(&mut out, *code, &p, true_color_code(*code));
            }
            out.push((291, xr(291, &internal)));
            out.push((45, xr(45, &Val::Real(0.0))));
        }
        VisualGrouping::R2010 => {
            out.push((177, xr(177, &Val::Int(2))));
            out.push((291, xr(291, &internal)));
            for (i, code) in VISUALSTYLE_2010.iter().enumerate() {
                let p = props.get(i)?;
                push(&mut out, *code, p, true_color_code(*code));
                out.push((176, xr(176, &Val::Int(p.op))));
            }
        }
        VisualGrouping::R2013 => {
            out.push((177, xr(177, &Val::Int(3))));
            out.push((291, xr(291, &internal)));
            out.push((70, xr(70, &Val::Int(VISUALSTYLE_PROPERTIES.len() as i64))));
            for (p, code) in props.iter().zip(VISUALSTYLE_PROPERTIES) {
                push(&mut out, code, p, 420);
                out.push((176, xr(176, &Val::Int(p.op))));
            }
        }
    }
    Some(out)
}

/// A section or detail view style's groups laid out for files of version `ver`, when they are
/// laid out for another: from 2018 the shared part ends with a text and a number (AutoCAD gives
/// the style's name and 0), which earlier records don't have. `None` when they already fit.
fn regroup_view_style(items: &[(u16, XrValue)], ver: V) -> Option<Vec<(u16, XrValue)>> {
    let code_at = |i: usize| items.get(i).map(|x| x.0);
    // 100 AcDbModelDocViewStyle, 70, 3, 290, then (from 2018) 300 and 90.
    if code_at(0) != Some(100) || code_at(1) != Some(70) || code_at(2) != Some(3) || code_at(3) != Some(290) {
        return None;
    }
    let has = code_at(4) == Some(300) && code_at(5) == Some(90);
    let wants = ver >= V::R2018;
    if has == wants {
        return None;
    }
    let mut out = items.to_vec();
    if has {
        out.drain(4..6);
    } else {
        let name = items.get(2).map(|x| x.1.clone())?;
        out.splice(4..4, [(300, name), (90, XrValue::Int32(0))]);
    }
    Some(out)
}

/// A page setup's groups laid out for files of version `ver`, when they are laid out for
/// another: from 2004 the record holds the shade plot mode, resolution level and custom dpi
/// (76, 77, 78) after the line weight scale (147), and from 2007 the shade plot object (333).
/// Going to 2004 or later the three are given AutoCAD's defaults (DXF Reference, PLOTSETTINGS:
/// mode 0 "as displayed", level 2 "normal", 300 dpi) when they are missing; going to an older
/// version they and the shade plot object are left out. `None` when the groups already fit, or
/// have no line weight scale to place the shade plot settings after.
fn regroup_plot_settings(items: &[(u16, XrValue)], ver: V) -> Option<Vec<(u16, XrValue)>> {
    const SHADE: [u16; 3] = [76, 77, 78];
    let shade_at = |items: &[(u16, XrValue)]| -> Option<(usize, bool)> {
        let at = items.iter().position(|(code, _)| *code == 147)?.checked_add(1)?;
        let has = items.get(at..).is_some_and(|rest| rest.iter().map(|x| x.0).take(SHADE.len()).eq(SHADE));
        Some((at, has))
    };
    let (_, has_shade) = shade_at(items)?;
    let wants_shade = ver >= V::R2004;
    let stray_object = ver < V::R2007 && items.iter().any(|(code, _)| *code == 333);
    if has_shade == wants_shade && !stray_object {
        return None;
    }
    let mut out = items.to_vec();
    if ver < V::R2007 {
        out.retain(|(code, _)| *code != 333);
    }
    let (at, has_shade) = shade_at(&out)?;
    if has_shade && !wants_shade {
        out.drain(at..at + SHADE.len());
    } else if wants_shade && !has_shade {
        out.splice(at..at, [(76, XrValue::Int16(0)), (77, XrValue::Int16(2)), (78, XrValue::Int16(300))]);
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// Values
// ---------------------------------------------------------------------------

/// A value read from or for one field.
#[derive(Clone, Debug, PartialEq)]
enum Val {
    Int(i64),
    Real(f64),
    Str(String),
    Handle(Handle),
    Point(Vec3),
    /// A CmColor method word (and, for `D::Cmc`, the colour index DXF
    /// gives with it).
    Color(u32),
    List(Vec<Val>),
    Null,
}

fn xr(code: u16, v: &Val) -> XrValue {
    use super::nongraphic::{XrType, xr_type};
    let i = match v {
        Val::Int(i) => *i,
        Val::Real(f) => *f as i64,
        _ => 0,
    };
    let f = match v {
        Val::Real(f) => *f,
        Val::Int(i) => *i as f64,
        _ => 0.0,
    };
    match xr_type(code) {
        Some(XrType::Str) => XrValue::Str(match v {
            Val::Str(s) => s.clone(),
            _ => String::new(),
        }),
        Some(XrType::Point) => XrValue::Point(match v {
            Val::Point(p) => *p,
            _ => Vec3::ZERO,
        }),
        Some(XrType::Real) => XrValue::Real(f),
        Some(XrType::Int8) => XrValue::Int8(i as i8),
        Some(XrType::Int16) => XrValue::Int16(i as i16),
        Some(XrType::Int32) => XrValue::Int32(i as i32),
        Some(XrType::Int64) => XrValue::Int64(i),
        Some(XrType::Bool) => XrValue::Bool(i != 0),
        Some(XrType::Handle) => XrValue::Handle(match v {
            Val::Handle(h) => *h,
            _ => Handle::NULL,
        }),
        Some(XrType::Bytes) | None => XrValue::Int32(i as i32),
    }
}

fn from_xr(v: &XrValue) -> Val {
    match v {
        XrValue::Str(s) => Val::Str(s.clone()),
        XrValue::Point(p) => Val::Point(*p),
        XrValue::Real(f) => Val::Real(*f),
        XrValue::Int8(i) => Val::Int(*i as i64),
        XrValue::Int16(i) => Val::Int(*i as i64),
        XrValue::Int32(i) => Val::Int(*i as i64),
        XrValue::Int64(i) => Val::Int(*i),
        XrValue::Bool(b) => Val::Int(*b as i64),
        XrValue::Handle(h) => Val::Handle(*h),
        XrValue::Bytes(_) => Val::Null,
    }
}

/// DXF 62 (and 420) for a method word, as AutoCAD writes them: the nearest
/// index beside a true colour.
fn color_groups(code: u16, word: u32, out: &mut Vec<(u16, XrValue)>) {
    out.push((code, XrValue::Int16(index_of(word))));
    if word >> 24 == 0xC2 {
        out.push((true_color_code(code), XrValue::Int32((word & 0xFF_FFFF) as i32)));
    }
}

/// The colour index of a CmColor method word (the nearest one for a true colour).
fn index_of(word: u32) -> i16 {
    match word >> 24 {
        0xC0 => 256,
        0xC1 => 0,
        0xC2 => crate::read::model::color::nearest_aci((word >> 16) as u8, (word >> 8) as u8, word as u8) as i16,
        0xC3 => (word & 0xFF) as i16,
        0xC8 => 257,
        _ => 7,
    }
}

/// The group of a colour's true colour: 420 after 62, 421 after 63 and so on.
fn true_color_code(code: u16) -> u16 {
    match code {
        62..=69 => 420 + (code - 62),
        _ => 420,
    }
}

fn word_of(index: i64, rgb: Option<i64>) -> u32 {
    match rgb {
        Some(rgb) => 0xC200_0000 | (rgb as u32 & 0xFF_FFFF),
        None => match index {
            256 => 0xC000_0000,
            0 => 0xC100_0000,
            257 => 0xC800_0000,
            i => 0xC300_0000 | (i as u32 & 0xFF),
        },
    }
}

// ---------------------------------------------------------------------------
// Reading DWG
// ---------------------------------------------------------------------------

fn read(s: &mut Streams, own: u64, d: D) -> Result<Val> {
    Ok(match d {
        D::B => Val::Int(s.dat.b()? as i64),
        D::Bs => Val::Int(s.dat.bs()? as i16 as i64),
        D::Bl => Val::Int(s.dat.bl()? as i32 as i64),
        D::Bd => Val::Real(s.dat.bd()?),
        D::Rc => Val::Int(s.dat.rc()? as i64),
        D::Tv | D::Tz => Val::Str(s.tv()?),
        D::Rd2 => {
            let [x, y] = s.dat.rd2()?;
            Val::Point(Vec3::new(x, y, 0.0))
        }
        D::H(_) => Val::Handle(Handle(s.h_abs(own)?)),
        // Before 2004 a colour is its index alone.
        D::Cmc | D::CmcOr(_) | D::Word if s.ver < super::version::DwgVersion::R2004 => Val::Color(word_of(i64::from(s.dat.bs()? as i16), None)),
        D::Cmc | D::CmcOr(_) | D::Word => Val::Color(read_cmc(s)?),
    })
}

/// A colour in the form of 2004 and later: index (unused), method word, name flags.
fn read_cmc(s: &mut Streams) -> Result<u32> {
    let _index = s.dat.bs()?;
    let word = s.dat.bl()?;
    let names = s.dat.rc()?;
    if names != 0 {
        return Err(Error::format("named colour in a style object"));
    }
    Ok(word)
}

/// [`read_cmc`] the other way.
fn write_cmc(w: &mut ObjW, word: u32) {
    w.dat.bs(0);
    w.dat.bl(word);
    w.dat.rc(0);
}

fn decode_layout(s: &mut Streams, own: u64, l: &Layout) -> Result<Vec<(u16, XrValue)>> {
    let mut vals: Vec<Val> = vec![Val::Null; l.dxf.len()];
    for w in &l.dwg {
        match *w {
            W::K(d, want) => {
                let got = read(s, own, d)?;
                if got != Val::Int(want) {
                    return Err(Error::format(format!("expected {want}, found {got:?}")));
                }
            }
            W::I(i) => {
                vals[i] = match &l.dxf[i] {
                    G::V(_, d) | G::Tail(_, d, _) => read(s, own, *d)?,
                    G::OptH(_) => read(s, own, D::H(5))?,
                    G::Rep(_, cd, _, id) => {
                        let n = match read(s, own, *cd)? {
                            Val::Int(n) if (0..=10_000).contains(&n) => n as usize,
                            other => return Err(Error::format(format!("count {other:?}"))),
                        };
                        let mut list = Vec::with_capacity(n);
                        for _ in 0..n {
                            list.push(read(s, own, *id)?);
                        }
                        Val::List(list)
                    }
                    _ => Val::Null,
                };
            }
        }
    }
    let mut out = Vec::new();
    for (g, v) in l.dxf.iter().zip(&vals) {
        match g {
            G::M(name) => out.push((100, XrValue::Str(name.to_string()))),
            G::X(code, value) => out.push((*code, xr(*code, &Val::Int(*value)))),
            G::V(_, D::CmcOr(_)) if s.ver < V::R2004 => {}
            G::V(code, D::Cmc | D::CmcOr(_)) => match v {
                Val::Color(w) => color_groups(*code, *w, &mut out),
                _ => return Err(Error::format("colour expected")),
            },
            G::V(code, D::Word) => match v {
                Val::Color(w) => out.push((*code, XrValue::Int32(*w as i32))),
                _ => return Err(Error::format("colour expected")),
            },
            G::V(code, D::H(_)) => out.push((*code, XrValue::Handle(if let Val::Handle(h) = v { *h } else { Handle::NULL }))),
            G::V(code, _) | G::Tail(code, _, _) => out.push((*code, xr(*code, v))),
            G::OptH(code) => {
                if let Val::Handle(h) = v
                    && !h.is_null()
                {
                    out.push((*code, XrValue::Handle(*h)));
                }
            }
            G::Rep(cc, _, ic, _) => {
                let list = match v {
                    Val::List(l) => l.as_slice(),
                    _ => &[],
                };
                out.push((*cc, xr(*cc, &Val::Int(list.len() as i64))));
                for x in list {
                    out.push((*ic, xr(*ic, x)));
                }
            }
        }
    }
    Ok(out)
}

/// The groups of a style object from its DWG record, the common part and
/// common handles already read. `None` for types this module does not
/// know; an error for a record that does not fit its layout.
pub(crate) fn decode(kind: &str, s: &mut Streams, own: u64, d: &Lookup) -> Option<Result<Groups>> {
    if !Groups::KINDS.contains(&kind) || s.ver < since(kind) {
        return None;
    }
    let items = match kind {
        "DIMASSOC" => decode_dimassoc(s, own),
        "MATERIAL" => decode_material(s),
        "TABLESTYLE" => decode_tablestyle(s, own, d),
        "CELLSTYLEMAP" => decode_cellstylemap(s, own),
        "FIELD" => super::fields::decode_field(s, own),
        "FIELDLIST" => super::fields::decode_field_list(s, own),
        "PLOTSETTINGS" => decode_layout(s, own, &layout(kind, s.ver)?).map(|mut items| {
            // The plot view by its name, as DXF gives it.
            for (code, v) in &mut items {
                if *code == 6
                    && let XrValue::Handle(h) = v
                {
                    *v = XrValue::Str(d.view_name(*h));
                }
            }
            items
        }),
        k => decode_layout(s, own, &layout(k, s.ver)?),
    };
    Some(items.map(|items| Groups { kind: kind.to_string(), items }))
}

// ---------------------------------------------------------------------------
// Writing DWG
// ---------------------------------------------------------------------------

/// The groups of a record, walked in DXF order.
pub(super) struct Cur<'a> {
    items: &'a [(u16, XrValue)],
    at: usize,
    kind: &'a str,
}

impl<'a> Cur<'a> {
    pub(super) fn new(g: &'a Groups) -> Self {
        Cur { items: &g.items, at: 0, kind: &g.kind }
    }
    pub(super) fn peek(&self) -> Option<u16> {
        self.items.get(self.at).map(|x| x.0)
    }
    /// Groups not read yet.
    pub(super) fn left(&self) -> usize {
        self.items.len().saturating_sub(self.at)
    }
    pub(super) fn take(&mut self, code: u16) -> Result<&'a XrValue> {
        match self.items.get(self.at) {
            Some((c, v)) if *c == code => {
                self.at += 1;
                Ok(v)
            }
            other => Err(Error::format(format!("{}: group {code} expected at item {}, found {:?}", self.kind, self.at, other.map(|x| x.0)))),
        }
    }
    pub(super) fn int(&mut self, code: u16) -> Result<i64> {
        match from_xr(self.take(code)?) {
            Val::Int(i) => Ok(i),
            Val::Real(f) => Ok(f as i64),
            v => Err(Error::format(format!("{}: group {code}: number expected, {v:?}", self.kind))),
        }
    }
    pub(super) fn point(&mut self, code: u16) -> Result<Vec3> {
        match self.take(code)? {
            XrValue::Point(p) => Ok(*p),
            other => Err(Error::format(format!("{}: group {code} is {other:?}, a point expected", self.kind))),
        }
    }

    pub(super) fn real(&mut self, code: u16) -> Result<f64> {
        match from_xr(self.take(code)?) {
            Val::Real(f) => Ok(f),
            Val::Int(i) => Ok(i as f64),
            v => Err(Error::format(format!("{}: group {code}: number expected, {v:?}", self.kind))),
        }
    }
    pub(super) fn str(&mut self, code: u16) -> Result<String> {
        match self.take(code)? {
            XrValue::Str(s) => Ok(s.clone()),
            v => Err(Error::format(format!("{}: group {code}: text expected, {v:?}", self.kind))),
        }
    }
    /// Group `code` holding the text `want`.
    pub(super) fn word(&mut self, code: u16, want: &str) -> Result<()> {
        let got = self.str(code)?;
        if got == want { Ok(()) } else { Err(Error::format(format!("{}: {want} expected, {got:?}", self.kind))) }
    }
    pub(super) fn handle(&mut self, code: u16) -> Result<Handle> {
        match self.take(code)? {
            XrValue::Handle(h) => Ok(*h),
            v => Err(Error::format(format!("{}: group {code}: handle expected, {v:?}", self.kind))),
        }
    }
    pub(super) fn color(&mut self, code: u16) -> Result<u32> {
        let index = self.int(code)?;
        let tc = true_color_code(code);
        let rgb = if self.peek() == Some(tc) { Some(self.int(tc)?) } else { None };
        if self.peek() == Some(430) {
            return Err(Error::format(format!("{}: named colour", self.kind)));
        }
        Ok(word_of(index, rgb))
    }
    pub(super) fn done(&self) -> Result<()> {
        match self.items.get(self.at) {
            None => Ok(()),
            Some((c, _)) => Err(Error::format(format!("{}: unexpected group {c} at item {}", self.kind, self.at))),
        }
    }
}

/// Text AutoCAD ends with a zero byte in 8-bit files (up to 2004) when there is any.
pub(super) fn tz(w: &mut ObjW, s: &str) {
    if s.is_empty() || w.ver.has_string_stream() { w.tv(s) } else { w.tv(&format!("{s}\0")) }
}

fn write(w: &mut ObjW, d: D, v: &Val) -> Result<()> {
    let int = || match v {
        Val::Int(i) => Ok(*i),
        _ => Err(Error::format(format!("number expected, {v:?}"))),
    };
    match d {
        D::B => w.dat.b(int()? != 0),
        D::Bs => w.dat.bs(int()? as i16 as u16),
        D::Bl => w.dat.bl(int()? as i32 as u32),
        D::Bd => w.dat.bd(match v {
            Val::Real(f) => *f,
            Val::Int(i) => *i as f64,
            _ => return Err(Error::format("number expected")),
        }),
        D::Rc => w.dat.rc(int()? as u8),
        D::Rd2 => match v {
            Val::Point(p) => w.dat.rd2([p.x, p.y]),
            _ => return Err(Error::format("point expected")),
        },
        D::Tv => w.tv(match v {
            Val::Str(s) => s,
            _ => "",
        }),
        D::Tz => tz(
            w,
            match v {
                Val::Str(s) => s,
                _ => "",
            },
        ),
        D::H(code) => {
            let h = match v {
                Val::Handle(h) => *h,
                _ => Handle::NULL,
            };
            w.hdl.handle(code, h.0);
        }
        D::Cmc | D::CmcOr(_) | D::Word => {
            let word = match v {
                Val::Color(c) => *c,
                Val::Int(i) => *i as u32,
                _ => return Err(Error::format("colour expected")),
            };
            if w.ver < super::version::DwgVersion::R2004 {
                w.dat.bs(index_of(word) as u16);
            } else {
                write_cmc(w, word);
            }
        }
    }
    Ok(())
}

fn encode_layout(w: &mut ObjW, g: &Groups, l: &Layout) -> Result<()> {
    let mut c = Cur::new(g);
    let mut vals: Vec<Val> = vec![Val::Null; l.dxf.len()];
    for (i, f) in l.dxf.iter().enumerate() {
        vals[i] = match f {
            G::M(name) => {
                if c.str(100)? != *name {
                    return Err(Error::format(format!("{}: subclass {name} expected", g.kind)));
                }
                Val::Null
            }
            G::X(code, _) => {
                c.take(*code)?;
                Val::Null
            }
            // AutoCAD's DXF before 2004 leaves out the colours of some styles.
            G::V(code, D::CmcOr(index)) if c.peek() != Some(*code) => Val::Color(word_of(i64::from(*index), None)),
            G::V(code, D::Cmc | D::CmcOr(_)) => Val::Color(c.color(*code)?),
            G::V(code, D::Word) => Val::Color(c.int(*code)? as u32),
            G::V(code, D::Tv | D::Tz) => Val::Str(c.str(*code)?),
            G::V(code, D::H(_)) => Val::Handle(c.handle(*code)?),
            G::V(code, D::Bd) => Val::Real(c.real(*code)?),
            G::V(code, D::Rd2) => Val::Point(c.point(*code)?),
            G::V(code, _) => Val::Int(c.int(*code)?),
            G::Tail(code, _, missing) => Val::Int(if c.peek() == Some(*code) { c.int(*code)? } else { *missing }),
            G::OptH(code) => {
                if c.peek() == Some(*code) {
                    Val::Handle(c.handle(*code)?)
                } else {
                    Val::Handle(Handle::NULL)
                }
            }
            G::Rep(cc, _, ic, id) => {
                // Each item is one group: a count past the groups left is
                // damage, and must not size the allocation.
                let n = (c.int(*cc)?.max(0) as usize).min(c.left());
                let mut list = Vec::with_capacity(n);
                for _ in 0..n {
                    list.push(match id {
                        D::Bd => Val::Real(c.real(*ic)?),
                        D::Tv | D::Tz => Val::Str(c.str(*ic)?),
                        _ => Val::Int(c.int(*ic)?),
                    });
                }
                Val::List(list)
            }
        };
    }
    c.done()?;
    for step in &l.dwg {
        match *step {
            W::K(d, v) => write(w, d, &Val::Int(v))?,
            W::I(i) => match (&l.dxf[i], &vals[i]) {
                (G::V(_, d) | G::Tail(_, d, _), v) => write(w, *d, v)?,
                (G::OptH(_), v) => write(w, D::H(5), v)?,
                (G::Rep(_, cd, _, id), Val::List(list)) => {
                    write(w, *cd, &Val::Int(list.len() as i64))?;
                    for x in list {
                        write(w, *id, x)?;
                    }
                }
                _ => {}
            },
        }
    }
    Ok(())
}

/// Write a style object's type data and handles (after the common part
/// and common handles), with the text styles a table style refers to given.
pub(crate) fn encode_with(w: &mut ObjW, g: &Groups, lookup: &Lookup) -> Result<()> {
    if w.ver < since(&g.kind) {
        return Err(Error::unsupported(format!("{} before {:?}", g.kind, since(&g.kind))));
    }
    match g.kind.as_str() {
        "DIMASSOC" => encode_dimassoc(w, g),
        "MATERIAL" => encode_material(w, g),
        "TABLESTYLE" => encode_tablestyle(w, g, lookup),
        "CELLSTYLEMAP" => encode_cellstylemap(w, g),
        "FIELD" => super::fields::encode_field(w, g),
        "FIELDLIST" => super::fields::encode_field_list(w, g),
        "PLOTSETTINGS" => match layout("PLOTSETTINGS", w.ver) {
            Some(l) => {
                // The groups of a page setup read from a file of another version, laid out for
                // this one.
                let regrouped = regroup_plot_settings(&g.items, w.ver).map(|items| Groups { kind: g.kind.clone(), items });
                let g = regrouped.as_ref().unwrap_or(g);
                if w.ver < V::R2004 {
                    return encode_layout(w, g, &l);
                }
                // The plot view's handle, from its name.
                let items = g
                    .items
                    .iter()
                    .map(|(code, v)| match v {
                        XrValue::Str(name) if *code == 6 => (6, XrValue::Handle(lookup.view_handle(name))),
                        _ => (*code, v.clone()),
                    })
                    .collect();
                encode_layout(w, &Groups { kind: g.kind.clone(), items }, &l)
            }
            None => Err(Error::unsupported("PLOTSETTINGS is kept for DXF only")),
        },
        "ACDBSECTIONVIEWSTYLE" | "ACDBDETAILVIEWSTYLE" => {
            let regrouped = regroup_view_style(&g.items, w.ver).map(|items| Groups { kind: g.kind.clone(), items });
            match layout(&g.kind, w.ver) {
                Some(l) => encode_layout(w, regrouped.as_ref().unwrap_or(g), &l),
                None => Err(Error::unsupported(format!("{} is kept for DXF only", g.kind))),
            }
        }
        "VISUALSTYLE" => {
            let regrouped = match without_stray_colour(&g.items) {
                Some(cleaned) => Some(regroup_visual_style(&cleaned, w.ver).unwrap_or(cleaned)),
                None => regroup_visual_style(&g.items, w.ver),
            }
            .map(|items| Groups { kind: g.kind.clone(), items });
            match layout("VISUALSTYLE", w.ver) {
                Some(l) => encode_layout(w, regrouped.as_ref().unwrap_or(g), &l),
                None => Err(Error::unsupported("VISUALSTYLE is kept for DXF only")),
            }
        }
        k => match layout(k, w.ver) {
            Some(l) => encode_layout(w, g, &l),
            None => Err(Error::unsupported(format!("{k} is kept for DXF only"))),
        },
    }
}

/// The first version whose records of `kind` this module reads and writes:
/// the raster objects' layouts are the specification's, for every
/// version; the others come from AutoCAD 2027's R2013 and later files.
fn since(kind: &str) -> V {
    match kind {
        "IMAGEDEF" | "IMAGEDEF_REACTOR" | "RASTERVARIABLES" => V::R13,
        // The cell styles came with AutoCAD 2010: its records read as the later ones.
        "TABLESTYLE" => V::R2010,
        "VISUALSTYLE"
        | "MATERIAL"
        | "ACDBSECTIONVIEWSTYLE"
        | "ACDBDETAILVIEWSTYLE"
        | "CELLSTYLEMAP"
        | "SUN"
        | "PLOTSETTINGS"
        | "FIELD"
        | "FIELDLIST" => V::R2000,
        _ => V::R2013,
    }
}

/// Names and handles the codecs look up in the drawing: text styles by
/// name for the table style (DXF names its text style, DWG points at it).
pub(crate) struct Lookup {
    text_styles: Vec<(String, Handle)>,
    views: Vec<(String, Handle)>,
}

impl Lookup {
    #[cfg(test)]
    pub(crate) fn empty() -> Lookup {
        Lookup { text_styles: Vec::new(), views: Vec::new() }
    }

    /// The text styles and views by name and handle, as a reader that has its own tables knows
    /// them.
    pub(crate) fn from_names(text_styles: Vec<(String, Handle)>, views: Vec<(String, Handle)>) -> Lookup {
        Lookup { text_styles, views }
    }

    pub fn new(d: &Drawing) -> Lookup {
        let text_styles = d
            .objects
            .values()
            .filter_map(|o| match &o.kind {
                ObjectKind::TextStyle(t) => Some((t.name.clone(), o.handle)),
                ObjectKind::NamedRecord(r) if o.type_code == 0x35 => Some((r.name.clone(), o.handle)),
                _ => None,
            })
            .collect();
        let views = d
            .objects
            .values()
            .filter_map(|o| match &o.kind {
                ObjectKind::NamedRecord(r) if o.type_code == 0x3D => Some((r.name.clone(), o.handle)),
                _ => None,
            })
            .collect();
        Lookup { text_styles, views }
    }
    fn view_handle(&self, name: &str) -> Handle {
        if name.is_empty() {
            return Handle::NULL;
        }
        self.views.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, h)| *h).unwrap_or(Handle::NULL)
    }
    fn view_name(&self, h: Handle) -> String {
        self.views.iter().find(|(_, x)| *x == h).map(|(n, _)| n.clone()).unwrap_or_default()
    }
    fn style_handle(&self, name: &str) -> Handle {
        self.text_styles.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, h)| *h).unwrap_or(Handle::NULL)
    }
    fn style_name(&self, h: Handle) -> String {
        self.text_styles.iter().find(|(_, x)| *x == h).map(|(n, _)| n.clone()).unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------
// DIMASSOC
// ---------------------------------------------------------------------------

/// DIMASSOC: the dimension (330), the association flags (90: one bit per
/// point reference present, up to four), the transformation-space flag
/// (70) and rotated-dimension type (71), then each point reference: its
/// class (1), osnap type (72), main objects (331), subentity type (73),
/// graphics marker (91), geometry parameter (40), point (10) and whether
/// a last point reference follows (75). References with intersection
/// objects or xref paths are not handled.
fn decode_dimassoc(s: &mut Streams, own: u64) -> Result<Vec<(u16, XrValue)>> {
    let mut out = vec![(100, XrValue::Str("AcDbDimAssoc".into()))];
    let flags = s.dat.bl()?;
    let trans = s.dat.b()?;
    let rotated = s.dat.rc()?;
    let dim = s.h_abs(own)?;
    out.push((330, XrValue::Handle(Handle(dim))));
    out.push((90, XrValue::Int32(flags as i32)));
    out.push((70, XrValue::Int16(trans as i16)));
    out.push((71, XrValue::Int16(rotated as i16)));
    for bit in 0..4 {
        if flags & (1 << bit) == 0 {
            continue;
        }
        let class = s.tv()?;
        let osnap = s.dat.rc()?;
        let n = s.dat.bl()? as usize;
        if n > 64 {
            return Err(Error::format("DIMASSOC: object count"));
        }
        let mut mains = Vec::with_capacity(n);
        for _ in 0..n {
            mains.push(s.h_abs(own)?);
        }
        let subent = s.dat.bs()?;
        let marker = s.dat.bl()?;
        let extra = s.dat.bl()?;
        if extra != 0 {
            return Err(Error::format("DIMASSOC: intersection or xref data"));
        }
        let param = s.dat.bd()?;
        let p = s.dat.bd3()?;
        let last = s.dat.b()?;
        out.push((1, XrValue::Str(class)));
        out.push((72, XrValue::Int16(osnap as i16)));
        for m in mains {
            out.push((331, XrValue::Handle(Handle(m))));
        }
        out.push((73, XrValue::Int16(subent as i16)));
        out.push((91, XrValue::Int32(marker as i32)));
        out.push((40, XrValue::Real(param)));
        out.push((10, XrValue::Point(Vec3::new(p[0], p[1], p[2]))));
        out.push((75, XrValue::Int16(last as i16)));
    }
    Ok(out)
}

fn encode_dimassoc(w: &mut ObjW, g: &Groups) -> Result<()> {
    let mut c = Cur::new(g);
    if c.str(100)? != "AcDbDimAssoc" {
        return Err(Error::format("DIMASSOC: subclass"));
    }
    let dim = c.handle(330)?;
    let flags = c.int(90)?;
    w.dat.bl(flags as u32);
    w.dat.b(c.int(70)? != 0);
    w.dat.rc(c.int(71)? as u8);
    w.h(Ref::SoftPtr, dim);
    for bit in 0..4 {
        if flags & (1 << bit) == 0 {
            continue;
        }
        w.tv(&c.str(1)?);
        w.dat.rc(c.int(72)? as u8);
        let mut mains = Vec::new();
        while c.peek() == Some(331) {
            mains.push(c.handle(331)?);
        }
        w.dat.bl(mains.len() as u32);
        for m in mains {
            w.h(Ref::SoftPtr, m);
        }
        w.dat.bs(c.int(73)? as u16);
        w.dat.bl(c.int(91)? as u32);
        // Writers that follow the DXF reference give a 301 here, empty when
        // the reference has no intersection or xref data (AutoCAD leaves it
        // out then).
        if c.peek() == Some(301) && !c.str(301)?.is_empty() {
            return Err(Error::unsupported("DIMASSOC: intersection or xref data"));
        }
        w.dat.bl(0);
        w.dat.bd(c.real(40)?);
        let p = match from_xr(c.take(10)?) {
            Val::Point(p) => p,
            _ => return Err(Error::format("DIMASSOC: point expected")),
        };
        w.dat.bd3([p.x, p.y, p.z]);
        w.dat.b(c.int(75)? != 0);
    }
    c.done()
}

// ---------------------------------------------------------------------------
// MATERIAL
// ---------------------------------------------------------------------------

/// A colour of a material (ambient, diffuse, specular): its method (0 the object's colour, 1 its
/// own), its factor, and its own colour as an AcCmEntityColor word, held only with method 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MatColor {
    method: u8,
    factor: f64,
    value: Option<u32>,
}

/// A material's map: its blend factor, projection, tiling, automatic transform, transform matrix,
/// source (0 the scene, 1 an image file) and the file's name.
#[derive(Clone, Debug, PartialEq)]
struct MatMap {
    blend: f64,
    projection: u8,
    tiling: u8,
    auto_transform: u8,
    matrix: [f64; 16],
    source: u8,
    file: String,
}

/// A map's matrix when the DXF gives none.
const IDENTITY: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// A map's source: 0 for the scene, 1 for an image file.
const SCENE: u8 = 0;
const IMAGE_FILE: u8 = 1;

/// The groups of one map (DXF Reference, MATERIAL), in DXF order: blend factor, source, file
/// name, projection, tiling, automatic transform, matrix. Also the source a DXF that leaves it out
/// means here: an image file (AutoCAD's default, which AutoCAD 2027 gives its own materials, with
/// no file named), but the scene for the refraction map, as AutoCAD's files have it.
struct MapGroups {
    blend: u16,
    source: u16,
    file: u16,
    projection: u16,
    tiling: u16,
    auto_transform: u16,
    matrix: u16,
    absent_source: u8,
}

const fn map_groups(g: [u16; 7], absent_source: u8) -> MapGroups {
    MapGroups { blend: g[0], source: g[1], file: g[2], projection: g[3], tiling: g[4], auto_transform: g[5], matrix: g[6], absent_source }
}

/// The diffuse, specular, reflection, opacity, bump and refraction maps.
const MAPS: [MapGroups; 6] = [
    map_groups([42, 72, 3, 73, 74, 75, 43], IMAGE_FILE),
    map_groups([46, 77, 4, 78, 79, 170, 47], IMAGE_FILE),
    map_groups([48, 171, 6, 172, 173, 174, 49], IMAGE_FILE),
    map_groups([141, 175, 7, 176, 177, 178, 142], IMAGE_FILE),
    map_groups([143, 179, 8, 270, 271, 272, 144], IMAGE_FILE),
    map_groups([146, 273, 9, 274, 275, 276, 147], SCENE),
];

/// A map a DXF says nothing about: as in the materials AutoCAD puts in every drawing (blend 1,
/// box projection, tiled, no automatic transform, the identity).
fn absent_map(g: &MapGroups) -> MatMap {
    MatMap { blend: 1.0, projection: 2, tiling: 1, auto_transform: 1, matrix: IDENTITY, source: g.absent_source, file: String::new() }
}

/// What follows the maps from AutoCAD 2007: translucence (148), self-illumination (90),
/// reflectivity (468), illumination model (93), channels (94) and mode, which has no DXF group.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MatTail {
    translucence: f64,
    self_illumination: f64,
    reflectivity: f64,
    model: u32,
    channels: u32,
    mode: u32,
}

/// AutoCAD's default channels (group 94), which its DXF leaves out, is all seven; AutoCAD 2027
/// gives its own materials 63.
const ALL_CHANNELS: u32 = 127;
const ABSENT_TAIL: MatTail = MatTail { translucence: 0.0, self_illumination: 0.0, reflectivity: 0.0, model: 0, channels: ALL_CHANNELS, mode: 0 };

/// A material, its fields in the record's order: the name and description, the ambient and
/// diffuse colours, the diffuse map, the specular colour and map, the gloss, the reflection map,
/// the opacity and its map, the bump map, the refraction index and map, then (from 2007) the tail.
#[derive(Clone, Debug, PartialEq)]
struct Material {
    name: String,
    description: String,
    ambient: MatColor,
    diffuse: MatColor,
    specular: MatColor,
    gloss: f64,
    opacity: f64,
    refraction_index: f64,
    maps: [MatMap; 6],
    tail: MatTail,
}

fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits()
}

fn read_color(s: &mut Streams) -> Result<MatColor> {
    let method = s.dat.rc()?;
    let factor = s.dat.bd()?;
    let value = match method {
        0 => None,
        1 => Some(s.dat.bl()?),
        m => return Err(Error::unsupported(format!("MATERIAL: colour method {m}"))),
    };
    Ok(MatColor { method, factor, value })
}

fn write_color(w: &mut ObjW, c: MatColor) {
    w.dat.rc(c.method);
    w.dat.bd(c.factor);
    if let Some(v) = c.value.filter(|_| c.method == 1) {
        w.dat.bl(v);
    }
}

fn read_map(s: &mut Streams) -> Result<MatMap> {
    let blend = s.dat.bd()?;
    let (projection, tiling, auto_transform) = (s.dat.rc()?, s.dat.rc()?, s.dat.rc()?);
    let mut matrix = [0.0; 16];
    for m in &mut matrix {
        *m = s.dat.bd()?;
    }
    let source = s.dat.rc()?;
    let file = match source {
        SCENE => String::new(),
        IMAGE_FILE => s.tv()?,
        src => return Err(Error::unsupported(format!("MATERIAL: map source {src}"))),
    };
    Ok(MatMap { blend, projection, tiling, auto_transform, matrix, source, file })
}

fn write_map(w: &mut ObjW, m: &MatMap) {
    w.dat.bd(m.blend);
    w.dat.rc(m.projection);
    w.dat.rc(m.tiling);
    w.dat.rc(m.auto_transform);
    for v in m.matrix {
        w.dat.bd(v);
    }
    w.dat.rc(m.source);
    if m.source == IMAGE_FILE {
        tz(w, &m.file);
    }
}

fn read_material(s: &mut Streams) -> Result<Material> {
    let name = s.tv()?;
    let description = s.tv()?;
    let ambient = read_color(s)?;
    let diffuse = read_color(s)?;
    let diffuse_map = read_map(s)?;
    let specular = read_color(s)?;
    let specular_map = read_map(s)?;
    let gloss = s.dat.bd()?;
    let reflection_map = read_map(s)?;
    let opacity = s.dat.bd()?;
    let opacity_map = read_map(s)?;
    let bump_map = read_map(s)?;
    let refraction_index = s.dat.bd()?;
    let refraction_map = read_map(s)?;
    let tail = if s.ver >= V::R2007 {
        MatTail {
            translucence: s.dat.bd()?,
            self_illumination: s.dat.bd()?,
            reflectivity: s.dat.bd()?,
            model: s.dat.bl()?,
            channels: s.dat.bl()?,
            mode: s.dat.bl()?,
        }
    } else {
        ABSENT_TAIL
    };
    let maps = [diffuse_map, specular_map, reflection_map, opacity_map, bump_map, refraction_map];
    Ok(Material { name, description, ambient, diffuse, specular, gloss, opacity, refraction_index, maps, tail })
}

fn write_material(w: &mut ObjW, m: &Material) {
    tz(w, &m.name);
    tz(w, &m.description);
    write_color(w, m.ambient);
    write_color(w, m.diffuse);
    let [diffuse_map, specular_map, reflection_map, opacity_map, bump_map, refraction_map] = &m.maps;
    write_map(w, diffuse_map);
    write_color(w, m.specular);
    write_map(w, specular_map);
    w.dat.bd(m.gloss);
    write_map(w, reflection_map);
    w.dat.bd(m.opacity);
    write_map(w, opacity_map);
    write_map(w, bump_map);
    w.dat.bd(m.refraction_index);
    write_map(w, refraction_map);
    if w.ver >= V::R2007 {
        let t = m.tail;
        w.dat.bd(t.translucence);
        w.dat.bd(t.self_illumination);
        w.dat.bd(t.reflectivity);
        w.dat.bl(t.model);
        w.dat.bl(t.channels);
        w.dat.bl(t.mode);
    }
}

/// The groups of a material, in DXF order, each only when it is not what its absence means here.
fn material_groups(m: &Material) -> Result<Vec<(u16, XrValue)>> {
    let mut out = vec![(100, XrValue::Str("AcDbMaterial".into())), (1, XrValue::Str(m.name.clone()))];
    // DXF gives the description only when there is one.
    if !m.description.is_empty() {
        out.push((2, XrValue::Str(m.description.clone())));
    }
    let real = |out: &mut Vec<(u16, XrValue)>, code: u16, v: f64, absent: f64| {
        if !same(v, absent) {
            out.push((code, XrValue::Real(v)));
        }
    };
    let small = |out: &mut Vec<(u16, XrValue)>, code: u16, v: u8, absent: u8| {
        if v != absent {
            out.push((code, XrValue::Int16(i16::from(v))));
        }
    };
    let color = |out: &mut Vec<(u16, XrValue)>, codes: [u16; 3], c: MatColor| {
        small(out, codes[0], c.method, 0);
        real(out, codes[1], c.factor, 1.0);
        if let Some(v) = c.value {
            // An AcCmEntityColor word, as a 32-bit DXF integer.
            out.push((codes[2], XrValue::Int32(i32::from_ne_bytes(v.to_ne_bytes()))));
        }
    };
    let map = |out: &mut Vec<(u16, XrValue)>, g: &MapGroups, m: &MatMap| {
        let absent = absent_map(g);
        real(out, g.blend, m.blend, absent.blend);
        small(out, g.source, m.source, absent.source);
        if !m.file.is_empty() {
            out.push((g.file, XrValue::Str(m.file.clone())));
        }
        small(out, g.projection, m.projection, absent.projection);
        small(out, g.tiling, m.tiling, absent.tiling);
        small(out, g.auto_transform, m.auto_transform, absent.auto_transform);
        if m.matrix.iter().zip(IDENTITY).any(|(a, b)| !same(*a, b)) {
            out.extend(m.matrix.iter().map(|v| (g.matrix, XrValue::Real(*v))));
        }
    };
    let [g0, g1, g2, g3, g4, g5] = &MAPS;
    let [m0, m1, m2, m3, m4, m5] = &m.maps;
    color(&mut out, [70, 40, 90], m.ambient);
    color(&mut out, [71, 41, 91], m.diffuse);
    map(&mut out, g0, m0);
    real(&mut out, 44, m.gloss, 0.5);
    color(&mut out, [76, 45, 92], m.specular);
    map(&mut out, g1, m1);
    map(&mut out, g2, m2);
    real(&mut out, 140, m.opacity, 1.0);
    map(&mut out, g3, m3);
    map(&mut out, g4, m4);
    real(&mut out, 145, m.refraction_index, 1.0);
    map(&mut out, g5, m5);
    let t = m.tail;
    real(&mut out, 148, t.translucence, 0.0);
    real(&mut out, 90, t.self_illumination, 0.0);
    real(&mut out, 468, t.reflectivity, 0.0);
    let int = |out: &mut Vec<(u16, XrValue)>, code: u16, v: u32, absent: u32| -> Result<()> {
        if v != absent {
            let n = i32::try_from(v).map_err(|_| Error::format(format!("MATERIAL: group {code} value {v}")))?;
            out.push((code, XrValue::Int32(n)));
        }
        Ok(())
    };
    int(&mut out, 93, t.model, 0)?;
    int(&mut out, 94, t.channels, ALL_CHANNELS)?;
    // The mode has no DXF group: only AutoCAD's default can be carried.
    if t.mode != 0 {
        return Err(Error::unsupported(format!("MATERIAL: mode {}", t.mode)));
    }
    Ok(out)
}

/// A material from its DXF groups, in DXF order; a group left out means what [`material_groups`]
/// leaves it out for.
fn material_from(g: &Groups) -> Result<Material> {
    let mut c = Cur::new(g);
    if c.str(100)? != "AcDbMaterial" {
        return Err(Error::format("MATERIAL: subclass"));
    }
    let name = c.str(1)?;
    let description = if c.peek() == Some(2) { c.str(2)? } else { String::new() };
    let small = |c: &mut Cur<'_>, code: u16, absent: u8| -> Result<u8> {
        if c.peek() != Some(code) {
            return Ok(absent);
        }
        let v = c.int(code)?;
        u8::try_from(v).map_err(|_| Error::unsupported(format!("MATERIAL: group {code} value {v}")))
    };
    // A real as a number, or as the text a DXF integer group (90, the self-illumination) may
    // carry it in: never cut to a whole number.
    let real = |c: &mut Cur<'_>, code: u16, absent: f64| -> Result<f64> {
        if c.peek() != Some(code) {
            return Ok(absent);
        }
        if let Some((_, XrValue::Str(s))) = c.items.get(c.at) {
            let v = s.trim().parse::<f64>().ok().filter(|v| v.is_finite());
            let v = v.ok_or_else(|| Error::format(format!("MATERIAL: group {code}: number expected, {s:?}")))?;
            c.at += 1;
            return Ok(v);
        }
        c.real(code)
    };
    let color = |c: &mut Cur<'_>, codes: [u16; 3]| -> Result<MatColor> {
        let method = small(c, codes[0], 0)?;
        let factor = real(c, codes[1], 1.0)?;
        // The ambient colour's value shares its group (90) with the self-illumination at the
        // end: it is the colour's only when the colour is one of its own (method 1), which is
        // when [`material_groups`] gives it.
        let value = if c.peek() == Some(codes[2]) && (method == 1 || codes[2] != 90) { Some(c.int(codes[2])?) } else { None };
        match (method, value) {
            (0, _) => Ok(MatColor { method, factor, value: None }),
            // The word as a 32-bit integer, either sign.
            (1, Some(v)) => Ok(MatColor { method, factor, value: Some(u32::try_from(v.rem_euclid(1 << 32)).unwrap_or(0)) }),
            (1, None) => Err(Error::format("MATERIAL: a colour of its own with no colour")),
            (m, _) => Err(Error::unsupported(format!("MATERIAL: colour method {m}"))),
        }
    };
    let map = |c: &mut Cur<'_>, g: &MapGroups| -> Result<MatMap> {
        let absent = absent_map(g);
        let blend = real(c, g.blend, absent.blend)?;
        let source = small(c, g.source, absent.source)?;
        let file = if c.peek() == Some(g.file) { c.str(g.file)? } else { String::new() };
        let projection = small(c, g.projection, absent.projection)?;
        let tiling = small(c, g.tiling, absent.tiling)?;
        let auto_transform = small(c, g.auto_transform, absent.auto_transform)?;
        let mut matrix = IDENTITY;
        if c.peek() == Some(g.matrix) {
            for m in &mut matrix {
                *m = c.real(g.matrix)?;
            }
        }
        if source != SCENE && source != IMAGE_FILE {
            return Err(Error::unsupported(format!("MATERIAL: map source {source}")));
        }
        if source == SCENE && !file.is_empty() {
            return Err(Error::format("MATERIAL: a file named for a map from the scene"));
        }
        Ok(MatMap { blend, projection, tiling, auto_transform, matrix, source, file })
    };
    let [g0, g1, g2, g3, g4, g5] = &MAPS;
    let ambient = color(&mut c, [70, 40, 90])?;
    let diffuse = color(&mut c, [71, 41, 91])?;
    let m0 = map(&mut c, g0)?;
    let gloss = real(&mut c, 44, 0.5)?;
    let specular = color(&mut c, [76, 45, 92])?;
    let m1 = map(&mut c, g1)?;
    let m2 = map(&mut c, g2)?;
    let opacity = real(&mut c, 140, 1.0)?;
    let m3 = map(&mut c, g3)?;
    let m4 = map(&mut c, g4)?;
    let refraction_index = real(&mut c, 145, 1.0)?;
    let m5 = map(&mut c, g5)?;
    let int = |c: &mut Cur<'_>, code: u16, absent: u32| -> Result<u32> {
        if c.peek() != Some(code) {
            return Ok(absent);
        }
        let v = c.int(code)?;
        u32::try_from(v).map_err(|_| Error::format(format!("MATERIAL: group {code} value {v}")))
    };
    let tail = MatTail {
        translucence: real(&mut c, 148, 0.0)?,
        self_illumination: real(&mut c, 90, 0.0)?,
        reflectivity: real(&mut c, 468, 0.0)?,
        model: int(&mut c, 93, 0)?,
        channels: int(&mut c, 94, ALL_CHANNELS)?,
        mode: 0,
    };
    c.done()?;
    Ok(Material { name, description, ambient, diffuse, specular, gloss, opacity, refraction_index, maps: [m0, m1, m2, m3, m4, m5], tail })
}

fn decode_material(s: &mut Streams) -> Result<Vec<(u16, XrValue)>> {
    material_groups(&read_material(s)?)
}

fn encode_material(w: &mut ObjW, g: &Groups) -> Result<()> {
    write_material(w, &material_from(g)?);
    Ok(())
}

// ---------------------------------------------------------------------------
// CELLSTYLEMAP
// ---------------------------------------------------------------------------

/// The most cell styles a map, and borders a table format, are read with.
const MAX_CELL_STYLES: u32 = 1 << 12;
const MAX_BORDERS: u32 = 6;

/// The cell styles of a table style that files before 2010 keep beside it, for AutoCAD 2008
/// and later (the record of a table style then holds the older row styles): the count, then
/// each style's table format, id, type and name. DXF wraps each part in a named begin and end.
fn decode_cellstylemap(s: &mut Streams, own: u64) -> Result<Vec<(u16, XrValue)>> {
    let n = s.dat.bl()?;
    if n > MAX_CELL_STYLES {
        return Err(Error::format(format!("CELLSTYLEMAP: {n} cell styles")));
    }
    let mut out = vec![(100, XrValue::Str("AcDbCellStyleMap".into())), (90, XrValue::Int32(n as i32))];
    let text = |out: &mut Vec<(u16, XrValue)>, code: u16, s: &str| out.push((code, XrValue::Str(s.to_string())));
    for _ in 0..n {
        text(&mut out, 300, "CELLSTYLE");
        decode_table_format(s, own, &mut out)?;
        text(&mut out, 1, "CELLSTYLE_BEGIN");
        out.push((90, XrValue::Int32(s.dat.bl()? as i32)));
        out.push((91, XrValue::Int32(s.dat.bl()? as i32)));
        out.push((300, XrValue::Str(s.tv()?)));
        text(&mut out, 309, "CELLSTYLE_END");
    }
    Ok(out)
}

fn decode_table_format(s: &mut Streams, own: u64, out: &mut Vec<(u16, XrValue)>) -> Result<()> {
    let text = |out: &mut Vec<(u16, XrValue)>, code: u16, s: &str| out.push((code, XrValue::Str(s.to_string())));
    let int = |out: &mut Vec<(u16, XrValue)>, code: u16, v: u32| out.push((code, XrValue::Int32(v as i32)));
    // A 2008 object: its colours take the full form in every version.
    let color = |s: &mut Streams, out: &mut Vec<(u16, XrValue)>| -> Result<()> {
        color_groups(62, read_cmc(s)?, out);
        Ok(())
    };
    text(out, 1, "TABLEFORMAT_BEGIN");
    int(out, 90, s.dat.bl()?);
    let data = s.dat.bs()?;
    out.push((170, XrValue::Int16(data as i16)));
    if data != 0 {
        int(out, 91, s.dat.bl()?);
        int(out, 92, s.dat.bl()?);
        color(s, out)?;
        int(out, 93, s.dat.bl()?);
        text(out, 300, "CONTENTFORMAT");
        text(out, 1, "CONTENTFORMAT_BEGIN");
        for code in [90, 91, 92, 93] {
            int(out, code, s.dat.bl()?);
        }
        out.push((300, XrValue::Str(s.tv()?)));
        out.push((40, XrValue::Real(s.dat.bd()?)));
        out.push((140, XrValue::Real(s.dat.bd()?)));
        int(out, 94, s.dat.bl()?);
        color(s, out)?;
        out.push((340, XrValue::Handle(Handle(s.h_abs(own)?))));
        out.push((144, XrValue::Real(s.dat.bd()?)));
        text(out, 309, "CONTENTFORMAT_END");
        let margins = s.dat.bs()?;
        out.push((171, XrValue::Int16(margins as i16)));
        if margins != 0 {
            text(out, 301, "MARGIN");
            text(out, 1, "CELLMARGIN_BEGIN");
            for _ in 0..6 {
                out.push((40, XrValue::Real(s.dat.bd()?)));
            }
            text(out, 309, "CELLMARGIN_END");
        }
        let borders = s.dat.bl()?;
        if borders > MAX_BORDERS {
            return Err(Error::format(format!("CELLSTYLEMAP: {borders} borders")));
        }
        int(out, 94, borders);
        for _ in 0..borders {
            let mask = s.dat.bl()?;
            if mask != 0 {
                int(out, 95, mask);
                text(out, 302, "GRIDFORMAT");
                text(out, 1, "GRIDFORMAT_BEGIN");
                int(out, 90, s.dat.bl()?);
                int(out, 91, s.dat.bl()?);
                color(s, out)?;
                int(out, 92, s.dat.bl()?);
                out.push((340, XrValue::Handle(Handle(s.h_abs(own)?))));
                int(out, 93, s.dat.bl()?);
                out.push((40, XrValue::Real(s.dat.bd()?)));
            }
            text(out, 309, "GRIDFORMAT_END");
        }
    }
    text(out, 309, "TABLEFORMAT_END");
    Ok(())
}

/// [`decode_cellstylemap`] the other way. AutoCAD 2010 and later keep the cell styles in the
/// table style and write no map.
fn encode_cellstylemap(w: &mut ObjW, g: &Groups) -> Result<()> {
    if w.ver >= V::R2010 {
        return Err(Error::unsupported("CELLSTYLEMAP: from 2010 the table style holds its cell styles"));
    }
    let mut c = Cur::new(g);
    if c.str(100)? != "AcDbCellStyleMap" {
        return Err(Error::format("CELLSTYLEMAP: subclass"));
    }
    let n = c.int(90)?;
    // Each cell style takes several groups: a count past the groups left is damage.
    let n =
        u32::try_from(n).ok().filter(|n| *n <= MAX_CELL_STYLES && (*n as usize) <= c.left()).ok_or_else(|| Error::format("CELLSTYLEMAP: count"))?;
    w.dat.bl(n);
    for _ in 0..n {
        c.word(300, "CELLSTYLE")?;
        encode_table_format(w, &mut c)?;
        c.word(1, "CELLSTYLE_BEGIN")?;
        w.dat.bl(c.int(90)? as u32);
        w.dat.bl(c.int(91)? as u32);
        tz(w, &c.str(300)?);
        c.word(309, "CELLSTYLE_END")?;
    }
    c.done()
}

fn encode_table_format(w: &mut ObjW, c: &mut Cur) -> Result<()> {
    let color = |w: &mut ObjW, c: &mut Cur| -> Result<()> {
        write_cmc(w, c.color(62)?);
        Ok(())
    };
    c.word(1, "TABLEFORMAT_BEGIN")?;
    w.dat.bl(c.int(90)? as u32);
    let data = c.int(170)?;
    w.dat.bs(data as u16);
    if data != 0 {
        w.dat.bl(c.int(91)? as u32);
        w.dat.bl(c.int(92)? as u32);
        color(w, c)?;
        w.dat.bl(c.int(93)? as u32);
        c.word(300, "CONTENTFORMAT")?;
        c.word(1, "CONTENTFORMAT_BEGIN")?;
        for code in [90, 91, 92, 93] {
            w.dat.bl(c.int(code)? as u32);
        }
        tz(w, &c.str(300)?);
        w.dat.bd(c.real(40)?);
        w.dat.bd(c.real(140)?);
        w.dat.bl(c.int(94)? as u32);
        color(w, c)?;
        w.hdl.handle(5, c.handle(340)?.0);
        w.dat.bd(c.real(144)?);
        c.word(309, "CONTENTFORMAT_END")?;
        let margins = c.int(171)?;
        w.dat.bs(margins as u16);
        if margins != 0 {
            c.word(301, "MARGIN")?;
            c.word(1, "CELLMARGIN_BEGIN")?;
            for _ in 0..6 {
                w.dat.bd(c.real(40)?);
            }
            c.word(309, "CELLMARGIN_END")?;
        }
        let borders = u32::try_from(c.int(94)?).ok().filter(|n| *n <= MAX_BORDERS).ok_or_else(|| Error::format("CELLSTYLEMAP: borders"))?;
        w.dat.bl(borders);
        for _ in 0..borders {
            if c.peek() == Some(95) {
                w.dat.bl(c.int(95)? as u32);
                c.word(302, "GRIDFORMAT")?;
                c.word(1, "GRIDFORMAT_BEGIN")?;
                w.dat.bl(c.int(90)? as u32);
                w.dat.bl(c.int(91)? as u32);
                color(w, c)?;
                w.dat.bl(c.int(92)? as u32);
                w.hdl.handle(5, c.handle(340)?.0);
                w.dat.bl(c.int(93)? as u32);
                w.dat.bd(c.real(40)?);
            } else {
                w.dat.bl(0);
            }
            c.word(309, "GRIDFORMAT_END")?;
        }
    }
    c.word(309, "TABLEFORMAT_END")
}

// ---------------------------------------------------------------------------
// TABLESTYLE
// ---------------------------------------------------------------------------

/// One row style of a table style as DXF gives it (the pre-2008 layout
/// AutoCAD still writes to DXF): text style, height, alignment, text and
/// fill colours, data type and unit, format.
#[derive(Debug, Clone, PartialEq)]
struct RowStyle {
    text_style: Handle,
    height: f64,
    alignment: i64,
    text_color: i64,
    fill_color: i64,
    fill_on: bool,
    data_type: i64,
    unit_type: i64,
    format: String,
}

/// The borders DXF gives each row (lineweight, visibility, colour, six
/// times), as every row of AutoCAD's default table style has them; the
/// DWG record then stores no border.
const DEFAULT_BORDER: (i64, i64, i64) = (-2, 1, 0);

/// The table style in DWG (spec §20.4.101.2, R24): a header, the "Table"
/// cell style, then the title, header and data cell styles, each a cell
/// style (§20.4.101.4) with no margin overrides and no borders. AutoCAD's
/// DXF gives the pre-2008 layout (rows in the order data, title, header);
/// both carry the same values for a style with default borders and
/// margins, which is what this handles.
fn decode_tablestyle(s: &mut Streams, own: u64, d: &Lookup) -> Result<Vec<(u16, XrValue)>> {
    let version = s.dat.rc()?;
    let description = s.tv()?;
    let flow = s.dat.bl()?;
    let next_id = s.dat.bl()?;
    if next_id != 101 {
        return Err(Error::format("TABLESTYLE: custom cell styles"));
    }
    let _owner = s.h_abs(own)?;
    let table = read_cell_style(s, own)?;
    let (id, class, name) = (s.dat.bl()?, s.dat.bl()?, s.tv()?);
    if (id, class, name.as_str()) != (4, 2, "Table") || table.1 != 0 {
        return Err(Error::format("TABLESTYLE: unexpected table cell style"));
    }
    let n = s.dat.bl()?;
    if n != 3 {
        return Err(Error::format("TABLESTYLE: cell style count"));
    }
    let mut rows = Vec::new();
    for want in 1..=3u32 {
        let pre = s.dat.bl()?;
        let (row, merge) = read_cell_style(s, own)?;
        let (id, _class, _name) = (s.dat.bl()?, s.dat.bl()?, s.tv()?);
        if pre != want || id != want || merge != if want == 1 { 0x8000 } else { 0 } {
            return Err(Error::format("TABLESTYLE: unexpected cell style"));
        }
        rows.push(row);
    }
    let mut out = vec![
        (100, XrValue::Str("AcDbTableStyle".into())),
        (280, XrValue::Int8(version as i8)),
        (3, XrValue::Str(description)),
        (70, XrValue::Int16(flow as i16)),
        (71, XrValue::Int16(0)),
        (40, XrValue::Real(0.06)),
        (41, XrValue::Real(0.06)),
        (280, XrValue::Int8(0)),
        (281, XrValue::Int8(0)),
    ];
    // DXF order: data, title, header.
    for row in [&rows[2], &rows[0], &rows[1]] {
        out.push((7, XrValue::Str(d.style_name(row.text_style))));
        out.push((140, XrValue::Real(row.height)));
        out.push((170, XrValue::Int16(row.alignment as i16)));
        out.push((62, XrValue::Int16(row.text_color as i16)));
        out.push((63, XrValue::Int16(row.fill_color as i16)));
        out.push((283, XrValue::Int8(row.fill_on as i8)));
        out.push((90, XrValue::Int32(row.data_type as i32)));
        out.push((91, XrValue::Int32(row.unit_type as i32)));
        out.push((1, XrValue::Str(row.format.clone())));
        for k in 0..6u16 {
            out.push((274 + k, XrValue::Int16(DEFAULT_BORDER.0 as i16)));
            out.push((284 + k, XrValue::Int8(DEFAULT_BORDER.1 as i8)));
            out.push((64 + k, XrValue::Int16(DEFAULT_BORDER.2 as i16)));
        }
    }
    Ok(out)
}

/// A cell style with data, no margin overrides and no borders; returns the
/// row values and the merge flags.
fn read_cell_style(s: &mut Streams, own: u64) -> Result<(RowStyle, u32)> {
    let kind = s.dat.bl()?;
    let has_data = s.dat.bs()?;
    if kind != 5 || has_data != 1 {
        return Err(Error::format("TABLESTYLE: cell style without data"));
    }
    let overrides = s.dat.bl()?;
    let merge = s.dat.bl()?;
    let background = read(s, own, D::Cmc)?;
    let layout = s.dat.bl()?;
    let (cf90, cf91) = (s.dat.bl()?, s.dat.bl()?);
    let data_type = s.dat.bl()? as i64;
    let unit_type = s.dat.bl()? as i64;
    let format = s.tv()?;
    let rotation = s.dat.bd()?;
    let block_scale = s.dat.bd()?;
    let alignment = s.dat.bl()? as i64;
    let color = read(s, own, D::Cmc)?;
    let text_style = Handle(s.h_abs(own)?);
    let height = s.dat.bd()?;
    let margins = s.dat.bs()?;
    let borders = s.dat.bl()?;
    if overrides != 0 || layout != 1 || cf90 != 0 || cf91 != 0 || rotation != 0.0 || block_scale != 1.0 || margins != 0 || borders != 0 {
        return Err(Error::format("TABLESTYLE: cell style with overrides, margins or borders"));
    }
    let (fill_on, fill_color) = match background {
        Val::Color(0xC800_0000) => (false, 7),
        Val::Color(w) => (true, aci_of(w)),
        _ => (false, 7),
    };
    let text_color = match color {
        Val::Color(w) => aci_of(w),
        _ => 0,
    };
    Ok((RowStyle { text_style, height, alignment, text_color, fill_color, fill_on, data_type, unit_type, format }, merge))
}

fn aci_of(word: u32) -> i64 {
    let mut v = Vec::new();
    color_groups(62, word, &mut v);
    match v[0].1 {
        XrValue::Int16(i) => i as i64,
        _ => 7,
    }
}

fn write_cell_style(w: &mut ObjW, row: &RowStyle, merge: u32, text_style: Handle) {
    w.dat.bl(5);
    w.dat.bs(1);
    w.dat.bl(0);
    w.dat.bl(merge);
    let bg = if row.fill_on { word_of(row.fill_color, None) } else { 0xC800_0000 };
    write(w, D::Cmc, &Val::Color(bg)).ok();
    w.dat.bl(1);
    w.dat.bl(0);
    w.dat.bl(0);
    w.dat.bl(row.data_type as u32);
    w.dat.bl(row.unit_type as u32);
    w.tv(&row.format);
    w.dat.bd(0.0);
    w.dat.bd(1.0);
    w.dat.bl(row.alignment as u32);
    write(w, D::Cmc, &Val::Color(word_of(row.text_color, None))).ok();
    w.h(Ref::HardPtr, text_style);
    w.dat.bd(row.height);
    w.dat.bs(0);
    w.dat.bl(0);
}

/// Groups a table style's row may hold after its text style (7).
fn is_row_group(code: u16) -> bool {
    matches!(code, 140 | 170 | 62 | 63 | 283 | 90 | 91 | 1 | 274..=279 | 284..=289 | 64..=69)
}

/// One row style of a table style: its text style (7), then its groups up
/// to the next row's text style or the end, in whatever order the file has
/// them. AutoCAD interleaves each border's lineweight, visibility and
/// colour (274, 284, 64, 275, …); the DXF reference lists them by kind
/// (274–279, 284–289, 64–69), which other writers follow, and its older
/// layout has no cell data type, unit type or format (90, 91, 1), which
/// then take the values AutoCAD writes (512, 0, none).
fn row_style(c: &mut Cur<'_>, d: &Lookup) -> Result<RowStyle> {
    let style = c.str(7)?;
    let start = c.at;
    while c.peek().is_some_and(|code| code != 7) {
        c.at += 1;
    }
    let groups = c.items.get(start..c.at).unwrap_or_default();
    let kind = c.kind;
    if let Some((code, _)) = groups.iter().find(|(code, _)| !is_row_group(*code)) {
        return Err(Error::format(format!("{kind}: unexpected group {code} in a row style")));
    }
    let value = |code: u16| groups.iter().find(|(c, _)| *c == code).map(|(_, v)| v);
    let number = |code: u16, missing: Option<f64>| -> Result<f64> {
        match value(code).map(from_xr) {
            Some(Val::Int(i)) => Ok(i as f64),
            Some(Val::Real(f)) => Ok(f),
            Some(v) => Err(Error::format(format!("{kind}: group {code}: number expected, {v:?}"))),
            None => missing.ok_or_else(|| Error::format(format!("{kind}: a row style without group {code}"))),
        }
    };
    let int = |code: u16, missing: Option<i64>| number(code, missing.map(|m| m as f64)).map(|f| f as i64);
    let format = match value(1) {
        Some(XrValue::Str(s)) => s.clone(),
        Some(v) => return Err(Error::format(format!("{kind}: group 1: text expected, {v:?}"))),
        None => String::new(),
    };
    for k in 0..6u16 {
        let border = (int(274 + k, Some(DEFAULT_BORDER.0))?, int(284 + k, Some(DEFAULT_BORDER.1))?, int(64 + k, Some(DEFAULT_BORDER.2))?);
        if border != DEFAULT_BORDER {
            return Err(Error::unsupported("TABLESTYLE: borders other than the default"));
        }
    }
    Ok(RowStyle {
        text_style: d.style_handle(&style),
        height: number(140, None)?,
        alignment: int(170, None)?,
        text_color: int(62, None)?,
        fill_color: int(63, None)?,
        fill_on: int(283, None)? != 0,
        data_type: int(90, Some(512))?,
        unit_type: int(91, Some(0))?,
        format,
    })
}

fn encode_tablestyle(w: &mut ObjW, g: &Groups, d: &Lookup) -> Result<()> {
    let mut c = Cur::new(g);
    if c.str(100)? != "AcDbTableStyle" {
        return Err(Error::format("TABLESTYLE: subclass"));
    }
    // The DXF of AutoCAD 2007 and later starts with the version; the
    // reference's older layout, which other writers follow, has none.
    let version = if c.peek() == Some(280) { c.int(280)? } else { 0 };
    let description = c.str(3)?;
    let flow = c.int(70)?;
    let flags = c.int(71)?;
    let _h_margin = c.real(40)?;
    let _v_margin = c.real(41)?;
    let suppress_title = c.int(280)?;
    let suppress_header = c.int(281)?;
    if flags != 0 || suppress_title != 0 || suppress_header != 0 {
        return Err(Error::unsupported("TABLESTYLE: flags or suppressed rows"));
    }
    let mut rows = Vec::new();
    for _ in 0..3 {
        rows.push(row_style(&mut c, d)?);
    }
    c.done()?;
    let (data, title, header) = (&rows[0], &rows[1], &rows[2]);
    w.dat.rc(version as u8);
    w.tv(&description);
    w.dat.bl(flow as u32);
    w.dat.bl(101);
    w.h(Ref::HardOwner, Handle::NULL);
    // The "Table" cell style: AutoCAD's defaults, at the data rows' height.
    let table = RowStyle {
        text_style: Handle::NULL,
        alignment: 1,
        text_color: 0,
        fill_on: false,
        fill_color: 7,
        format: String::new(),
        data_type: 512,
        unit_type: 0,
        height: data.height,
    };
    write_cell_style(w, &table, 0, Handle::NULL);
    w.dat.bl(4);
    w.dat.bl(2);
    w.tv("Table");
    w.dat.bl(3);
    for (id, class, name, row, merge) in [(1u32, 1u32, "_TITLE", title, 0x8000u32), (2, 1, "_HEADER", header, 0), (3, 2, "_DATA", data, 0)] {
        w.dat.bl(id);
        write_cell_style(w, row, merge, row.text_style);
        w.dat.bl(id);
        w.dat.bl(class);
        w.tv(name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A style object's groups as DXF gives them, every value plain, and
    /// the repeated list claiming `claimed` items while holding two.
    fn groups(kind: &str, claimed: i32) -> Groups {
        let l = layout(kind, V::R2018).expect("a laid-out kind");
        let mut items = Vec::new();
        for f in &l.dxf {
            match f {
                G::M(name) => items.push((100, XrValue::Str(name.to_string()))),
                G::V(code, D::Tv | D::Tz) => items.push((*code, XrValue::Str(String::new()))),
                G::V(code, D::Bd) => items.push((*code, XrValue::Real(1.0))),
                G::V(code, D::H(_)) => items.push((*code, XrValue::Handle(Handle::NULL))),
                G::V(code, D::Cmc | D::CmcOr(_)) => items.push((*code, XrValue::Int16(256))),
                G::V(code, _) => items.push((*code, XrValue::Int32(0))),
                G::X(code, v) => items.push((*code, XrValue::Int16(*v as i16))),
                G::OptH(_) => {}
                G::Tail(code, _, v) => items.push((*code, XrValue::Int16(*v as i16))),
                G::Rep(count, _, item, _) => {
                    items.push((*count, XrValue::Int32(claimed)));
                    items.push((*item, XrValue::Real(0.5)));
                    items.push((*item, XrValue::Real(0.25)));
                }
            }
        }
        Groups { kind: kind.into(), items }
    }

    #[test]
    fn a_claimed_count_does_not_size_the_list() {
        let l = layout("ACDBSECTIONVIEWSTYLE", V::R2018).expect("laid out");
        // Sound: two items, both written.
        let mut w = ObjW::new(V::R2018);
        encode_layout(&mut w, &groups("ACDBSECTIONVIEWSTYLE", 2), &l).unwrap();
        // Two billion claimed: the list holds what is there, and nothing
        // the size of the claim is allocated (that aborted the process).
        let mut w = ObjW::new(V::R2018);
        encode_layout(&mut w, &groups("ACDBSECTIONVIEWSTYLE", i32::MAX), &l).unwrap();
    }

    /// AutoCAD 2027's ByLayer material as it saves it, every field after the name and
    /// description: in a 2018 file (the texts are in the text stream; `sab-2018.dwg` in the
    /// `acad-solids` test drawings) and a 2000 file (`regions-2000.dwg`). Its ByBlock is the
    /// same; its Global differs only in four matrices.
    const BYLAYER_2018: &str = concat!(
        "0000000001000000000101000000100000000100000001011010101001101010100110101010010000000100000000010100",
        "0000100000000100000001011010101001101010100110101010010000000100000000000000000000000000000000000000",
        "0000000000001110000000111111010000001000000001000000010110101010011010101001101010100100000001010100",
        "0000100000000100000001011010101001101010100110101010010000000101000000100000000100000001011010101001",
        "1010101001101010100100000001010100000010000000010000000101101010100110101010011010101001000000001010",
        "1010010011111110",
    );
    const BYLAYER_2000: &str = concat!(
        "0000000001000000000101000000100000000100000001011010101001101010100110101010010000000110000000000101",
        "0000001000000001000000010110101010011010101001101010100100000001100000000000000000000000000000000000",
        "0000000000000000111000000011111101000000100000000100000001011010101001101010100110101010010000000110",
        "0101000000100000000100000001011010101001101010100110101010010000000110010000001000000001000000010110",
        "1010100110101010011010101001000000011001010000001000000001000000010110101010011010101001101010100100",
        "000000",
    );

    fn bits_of(w: &crate::bits::BitWriter) -> String {
        (0..w.position()).map(|i| if w.bytes()[i / 8] & (0x80 >> (i % 8)) != 0 { '1' } else { '0' }).collect()
    }

    fn bytes_of(bits: &str) -> Vec<u8> {
        bits.as_bytes().chunks(8).map(|c| c.iter().enumerate().fold(0u8, |b, (i, ch)| b | u8::from(*ch == b'1') << (7 - i))).collect()
    }

    fn material(items: Vec<(u16, XrValue)>) -> Groups {
        Groups { kind: "MATERIAL".into(), items }
    }

    fn text(code: u16, s: &str) -> (u16, XrValue) {
        (code, XrValue::Str(s.into()))
    }

    /// A material as AutoCAD 2027's DXF gives it: the name, the matrices that are not the
    /// identity (the Global material's four, at 1/1250), the channels.
    fn autocad_2027(name: &str, scaled: &[u16]) -> Groups {
        let mut items = vec![text(100, "AcDbMaterial"), text(1, name)];
        for code in scaled {
            let m = [0.0008, 0.0, 0.0, 0.0, 0.0, 0.0008, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
            items.extend(m.iter().map(|v| (*code, XrValue::Real(*v))));
        }
        items.push((94, XrValue::Int32(63)));
        material(items)
    }

    /// Read the material whose record `w` holds.
    fn read_back(w: ObjW) -> Result<Vec<(u16, XrValue)>> {
        let ver = w.ver;
        let (dat, strs, has_strings, _) = w.into_streams();
        let (dat, strs) = (dat.into_bytes(), strs.into_bytes());
        let mut s = Streams {
            ver,
            codepage: 30,
            text: crate::records::text::TextDecoding::default(),
            dat: crate::bits::BitReader::new(&dat),
            strs: has_strings.then(|| crate::bits::BitReader::new(&strs)),
            hdl: None,
        };
        decode_material(&mut s)
    }

    #[test]
    fn autocad_2027s_materials_are_written_as_autocad_writes_them() {
        let mut w = ObjW::new(V::R2018);
        encode_material(&mut w, &autocad_2027("ByLayer", &[])).unwrap();
        assert_eq!(bits_of(&w.dat), BYLAYER_2018);
        // A 2000 file has no channels (AutoCAD's DXF 2000 gives none): the name ("ByLayer" and
        // the zero byte, after its length) and the empty description come first.
        let mut w = ObjW::new(V::R2000);
        encode_material(&mut w, &material(vec![text(100, "AcDbMaterial"), text(1, "ByLayer")])).unwrap();
        let bits = bits_of(&w.dat);
        assert_eq!(bits.len(), 10 + 8 * 8 + 2 + BYLAYER_2000.len());
        assert!(bits.ends_with(BYLAYER_2000), "{bits}");
    }

    #[test]
    fn autocad_2027s_materials_read_as_its_dxf_gives_them() {
        let bytes = bytes_of(BYLAYER_2018);
        let mut s = Streams {
            ver: V::R2018,
            codepage: 30,
            text: crate::records::text::TextDecoding::default(),
            dat: crate::bits::BitReader::with_bounds(&bytes, 0, BYLAYER_2018.len()),
            strs: None,
            hdl: None,
        };
        // No text stream here: the name reads empty.
        assert_eq!(decode_material(&mut s).unwrap(), autocad_2027("", &[]).items);
        assert_eq!(s.dat.remaining(), 0);
    }

    /// Materials of AutoCAD 2027 and of older versions (each map's source the scene, each matrix
    /// given) through a record of every version, back to the same groups. Before 2007 the
    /// record has no channels.
    /// Read a style object of `kind` whose record `w` holds (one with no handles).
    fn read_kind(w: ObjW, kind: &str) -> Result<Vec<(u16, XrValue)>> {
        let ver = w.ver;
        let (dat, strs, has_strings, _) = w.into_streams();
        let (dat, strs) = (dat.into_bytes(), strs.into_bytes());
        let mut s = Streams {
            ver,
            codepage: 30,
            text: crate::records::text::TextDecoding::default(),
            dat: crate::bits::BitReader::new(&dat),
            strs: has_strings.then(|| crate::bits::BitReader::new(&strs)),
            hdl: None,
        };
        let items = decode(kind, &mut s, 0, &Lookup::empty()).ok_or_else(|| Error::unsupported("no codec"))??.items;
        if s.dat.remaining() > 7 {
            return Err(Error::format(format!("{} bits left", s.dat.remaining())));
        }
        Ok(items)
    }

    /// The sun as AutoCAD's DXF gives it (a true colour after 63), through a record of every
    /// version from 2000, back to the same groups.
    #[test]
    fn the_sun_keeps_its_groups_in_every_version() {
        let groups = Groups {
            kind: "SUN".into(),
            items: vec![
                text(100, "AcDbSun"),
                (90, XrValue::Int32(1)),
                (290, XrValue::Bool(false)),
                (63, XrValue::Int16(7)),
                (421, XrValue::Int32(16_777_215)),
                (40, XrValue::Real(1.0)),
                (291, XrValue::Bool(true)),
                (91, XrValue::Int32(2_455_826)),
                (92, XrValue::Int32(54_000_000)),
                (292, XrValue::Bool(false)),
                (70, XrValue::Int16(2)),
                (71, XrValue::Int16(256)),
                (280, XrValue::Int8(1)),
            ],
        };
        for ver in [V::R2004, V::R2007, V::R2010, V::R2013, V::R2018] {
            let mut w = ObjW::new(ver);
            encode_with(&mut w, &groups, &Lookup::empty()).unwrap();
            assert_eq!(read_kind(w, "SUN").unwrap(), groups.items, "{ver:?}");
        }
        // Before 2004 a colour is its index alone.
        let mut w = ObjW::new(V::R2000);
        encode_with(&mut w, &groups, &Lookup::empty()).unwrap();
        let mut want = groups.items.clone();
        want.retain(|(code, _)| *code != 421);
        assert_eq!(read_kind(w, "SUN").unwrap(), want);
    }

    /// A render preset as AutoCAD's DXF gives it, through a 2013 and a 2018 record, back to the
    /// same groups; earlier versions have no codec for it.
    #[test]
    fn a_render_preset_keeps_its_groups() {
        let groups = Groups {
            kind: "RAPIDRTRENDERSETTINGS".into(),
            items: vec![
                text(100, "AcDbRenderSettings"),
                (90, XrValue::Int32(2)),
                text(1, "Coffee-Break Quality"),
                (290, XrValue::Bool(true)),
                (290, XrValue::Bool(false)),
                (290, XrValue::Bool(true)),
                (290, XrValue::Bool(true)),
                text(1, ""),
                text(1, "Renders for 10 minutes"),
                (90, XrValue::Int32(3)),
                text(100, "AcDbRapidRTRenderSettings"),
                (90, XrValue::Int32(3)),
                (70, XrValue::Int16(1)),
                (90, XrValue::Int32(1)),
                (90, XrValue::Int32(10)),
                (70, XrValue::Int16(1)),
                (70, XrValue::Int16(2)),
                (40, XrValue::Real(3.0)),
                (40, XrValue::Real(3.0)),
                (290, XrValue::Bool(true)),
            ],
        };
        for ver in [V::R2013, V::R2018] {
            let mut w = ObjW::new(ver);
            encode_with(&mut w, &groups, &Lookup::empty()).unwrap();
            assert_eq!(read_kind(w, "RAPIDRTRENDERSETTINGS").unwrap(), groups.items, "{ver:?}");
        }
        assert!(encode_with(&mut ObjW::new(V::R2010), &groups, &Lookup::empty()).is_err());
    }

    /// A page setup of a 2000 file, whose record names its plot view (2004 on: a handle, which
    /// the reader names by the drawing's views), back to the same groups.
    #[test]
    fn a_page_setup_keeps_its_groups() {
        let mut items = vec![text(100, "AcDbPlotSettings"), text(1, "Letter setup"), text(2, "Plotter.pc3"), text(4, "Letter"), text(6, "Detail A")];
        items.extend([40, 41, 42, 43].map(|c| (c, XrValue::Real(5.0))));
        items.extend([(44, XrValue::Real(215.9)), (45, XrValue::Real(279.4)), (46, XrValue::Real(1.5)), (47, XrValue::Real(-2.5))]);
        items.extend([(48, XrValue::Real(0.0)), (49, XrValue::Real(0.0)), (140, XrValue::Real(36.0)), (141, XrValue::Real(24.0))]);
        items.extend([(142, XrValue::Real(1.0)), (143, XrValue::Real(48.0))]);
        items.extend([(70, XrValue::Int16(688)), (72, XrValue::Int16(1)), (73, XrValue::Int16(1)), (74, XrValue::Int16(4))]);
        items.extend([
            text(7, "monochrome.ctb"),
            (75, XrValue::Int16(16)),
            (147, XrValue::Real(0.25)),
            (148, XrValue::Real(0.0)),
            (149, XrValue::Real(0.0)),
        ]);
        let groups = Groups { kind: "PLOTSETTINGS".into(), items };
        let mut w = ObjW::new(V::R2000);
        encode_with(&mut w, &groups, &Lookup::empty()).unwrap();
        assert_eq!(read_kind(w, "PLOTSETTINGS").unwrap(), groups.items);
    }

    /// Read a style object of `kind` whose record `w` holds, its handles with it, the views
    /// named by `lookup`.
    fn read_kind_with_handles(w: ObjW, kind: &str, lookup: &Lookup) -> Result<Vec<(u16, XrValue)>> {
        let ver = w.ver;
        let (dat, strs, has_strings, hdl) = w.into_streams();
        let (dat, strs, hdl) = (dat.into_bytes(), strs.into_bytes(), hdl.into_bytes());
        let mut s = Streams {
            ver,
            codepage: 30,
            text: crate::records::text::TextDecoding::default(),
            dat: crate::bits::BitReader::new(&dat),
            strs: has_strings.then(|| crate::bits::BitReader::new(&strs)),
            hdl: Some(crate::bits::BitReader::new(&hdl)),
        };
        let items = decode(kind, &mut s, 0, lookup).ok_or_else(|| Error::unsupported("no codec"))??.items;
        if s.dat.remaining() > 7 {
            return Err(Error::format(format!("{} bits left", s.dat.remaining())));
        }
        Ok(items)
    }

    /// A page setup's groups as a file of `ver` gives them: from 2004 the shade plot settings
    /// (draft mode "hidden", level "custom", 600 dpi) after the line weight scale, from 2007
    /// a shade plot object.
    fn page_setup(ver: V) -> Vec<(u16, XrValue)> {
        let mut items = vec![text(100, "AcDbPlotSettings"), text(1, "Letter setup"), text(2, "Plotter.pc3"), text(4, "Letter"), text(6, "Detail A")];
        items.extend([40, 41, 42, 43].map(|c| (c, XrValue::Real(5.0))));
        items.extend([(44, XrValue::Real(215.9)), (45, XrValue::Real(279.4)), (46, XrValue::Real(1.5)), (47, XrValue::Real(-2.5))]);
        items.extend([(48, XrValue::Real(0.0)), (49, XrValue::Real(0.0)), (140, XrValue::Real(36.0)), (141, XrValue::Real(24.0))]);
        items.extend([(142, XrValue::Real(1.0)), (143, XrValue::Real(48.0))]);
        items.extend([(70, XrValue::Int16(688)), (72, XrValue::Int16(1)), (73, XrValue::Int16(1)), (74, XrValue::Int16(4))]);
        items.extend([text(7, "monochrome.ctb"), (75, XrValue::Int16(16)), (147, XrValue::Real(0.25))]);
        if ver >= V::R2004 {
            items.extend([(76, XrValue::Int16(2)), (77, XrValue::Int16(5)), (78, XrValue::Int16(600))]);
        }
        items.extend([(148, XrValue::Real(0.0)), (149, XrValue::Real(0.0))]);
        if ver >= V::R2007 {
            items.push((333, XrValue::Handle(Handle(0x3B))));
        }
        items
    }

    /// A page setup read from a file of one version, saved as another: the shade plot settings
    /// get AutoCAD's defaults going to 2004 or later and are left out going to 2000, and the
    /// shade plot object is left out before 2007. Every other group is kept.
    #[test]
    fn a_page_setup_is_written_across_versions() {
        let lookup = Lookup::from_names(Vec::new(), vec![("Detail A".into(), Handle(0x2A))]);
        let all = [V::R2000, V::R2004, V::R2007, V::R2010, V::R2013, V::R2018];
        for from in all {
            for to in all {
                let groups = Groups { kind: "PLOTSETTINGS".into(), items: page_setup(from) };
                let mut w = ObjW::new(to);
                encode_with(&mut w, &groups, &lookup).unwrap_or_else(|e| panic!("{from:?} to {to:?}: {e}"));
                let mut want = page_setup(to);
                if from < V::R2004 && to >= V::R2004 {
                    // The defaults: as displayed, normal, 300 dpi.
                    for (code, v) in &mut want {
                        match code {
                            76 => *v = XrValue::Int16(0),
                            77 => *v = XrValue::Int16(2),
                            78 => *v = XrValue::Int16(300),
                            _ => {}
                        }
                    }
                }
                if from < V::R2007 {
                    want.retain(|(code, _)| *code != 333);
                }
                assert_eq!(read_kind_with_handles(w, "PLOTSETTINGS", &lookup).unwrap(), want, "{from:?} to {to:?}");
            }
        }
    }

    #[test]
    fn materials_keep_their_groups_in_every_version() {
        let mut older = vec![text(100, "AcDbMaterial"), text(1, "Global"), text(2, "A description")];
        for g in &MAPS {
            // Each map's source the scene: the refraction map's already is when DXF says nothing.
            if g.absent_source != SCENE {
                older.push((g.source, XrValue::Int16(0)));
            }
            older.extend((0..16).map(|i| (g.matrix, XrValue::Real(if i % 5 == 0 { 1.0 / 48.0 } else { 0.0 }))));
        }
        let older = material(older);
        for ver in [V::R2000, V::R2004, V::R2007, V::R2010, V::R2013, V::R2018] {
            for g in [&autocad_2027("ByLayer", &[]), &autocad_2027("Global", &[43, 49, 142, 144]), &older] {
                let mut w = ObjW::new(ver);
                encode_material(&mut w, g).unwrap();
                let mut want = g.items.clone();
                if ver < V::R2007 {
                    want.retain(|(code, _)| *code != 94);
                }
                assert_eq!(read_back(w).unwrap(), want, "{ver:?}");
            }
        }
    }

    /// A material of its own: colours of its own (a true colour word, as AutoCAD's DXF gives it),
    /// a diffuse map from an image file with planar projection, a bump map from the scene, the
    /// gloss, opacity and refraction index, and from 2007 the reflectivity, illumination model
    /// and channels. Every version keeps them; before 2007 the record has no tail.
    #[test]
    fn a_material_of_its_own_keeps_its_properties_in_every_version() {
        let rgb = XrValue::Int32(i32::from_ne_bytes(0xC2CA_D1EE_u32.to_ne_bytes()));
        let groups = material(vec![
            text(100, "AcDbMaterial"),
            text(1, "Painted steel"),
            text(2, "Blue grey"),
            (70, XrValue::Int16(1)),
            (90, rgb.clone()),
            (71, XrValue::Int16(1)),
            (41, XrValue::Real(0.75)),
            (91, rgb.clone()),
            (42, XrValue::Real(0.5)),
            text(3, "steel.png"),
            (73, XrValue::Int16(1)),
            (75, XrValue::Int16(2)),
            (44, XrValue::Real(0.1)),
            (76, XrValue::Int16(1)),
            (92, rgb),
            (77, XrValue::Int16(0)),
            (171, XrValue::Int16(0)),
            (140, XrValue::Real(0.9)),
            (175, XrValue::Int16(0)),
            (143, XrValue::Real(0.55)),
            (179, XrValue::Int16(0)),
            (145, XrValue::Real(1.5)),
            (468, XrValue::Real(0.1)),
            (93, XrValue::Int32(1)),
            (94, XrValue::Int32(0)),
        ]);
        for ver in [V::R2000, V::R2004, V::R2007, V::R2010, V::R2013, V::R2018] {
            let mut w = ObjW::new(ver);
            encode_material(&mut w, &groups).unwrap();
            let mut want = groups.items.clone();
            if ver < V::R2007 {
                want.retain(|(code, _)| !matches!(code, 148 | 468 | 93 | 94));
            }
            assert_eq!(read_back(w).unwrap(), want, "{ver:?}");
        }
        // A colour of its own needs the colour.
        let mut no_value = groups.items.clone();
        no_value.retain(|(code, _)| *code != 90);
        assert!(encode_material(&mut ObjW::new(V::R2018), &material(no_value)).is_err());
    }

    /// A material whose only property is its self-illumination (90, as the ambient colour's
    /// value is): the 90 is the self-illumination's, not an ambient colour's that the material
    /// doesn't have, and keeps its fraction, given as a real or as the text a DXF integer group
    /// carries. From 2007 the record keeps it; before 2007 it has no tail.
    #[test]
    fn a_material_keeps_its_self_illumination_alone() {
        for (given, kept) in [(XrValue::Real(0.5), 0.5), (XrValue::Real(2.0), 2.0), (XrValue::Str("0.5".into()), 0.5), (XrValue::Int32(3), 3.0)] {
            let groups = material(vec![text(100, "AcDbMaterial"), text(1, "Glow"), (90, given.clone())]);
            for ver in [V::R2000, V::R2004, V::R2007, V::R2010, V::R2013, V::R2018] {
                let mut w = ObjW::new(ver);
                encode_material(&mut w, &groups).unwrap();
                let mut want = vec![text(100, "AcDbMaterial"), text(1, "Glow")];
                if ver >= V::R2007 {
                    want.push((90, XrValue::Real(kept)));
                }
                assert_eq!(read_back(w).unwrap(), want, "{given:?} {ver:?}");
            }
        }
        // With an ambient colour of its own, the first 90 is the colour and the second the
        // self-illumination.
        let rgb = XrValue::Int32(i32::from_ne_bytes(0xC2CA_D1EE_u32.to_ne_bytes()));
        let groups = material(vec![text(100, "AcDbMaterial"), text(1, "Glow"), (70, XrValue::Int16(1)), (90, rgb), (90, XrValue::Real(0.5))]);
        let mut w = ObjW::new(V::R2018);
        encode_material(&mut w, &groups).unwrap();
        assert_eq!(read_back(w).unwrap(), groups.items);
        // Text that is not a number is refused, not read as 0.
        let groups = material(vec![text(100, "AcDbMaterial"), text(1, "Glow"), text(90, "bright")]);
        assert!(encode_material(&mut ObjW::new(V::R2018), &groups).is_err());
    }

    /// A material with a property the codec has no field for is an error, not a guess, both
    /// ways: the writer leaves it out (and counts it), the reader reports it.
    #[test]
    fn a_material_the_codec_does_not_handle_is_an_error() {
        let base = autocad_2027("ByLayer", &[]).items;
        let with = |extra: Vec<(u16, XrValue)>| {
            let mut items = base.clone();
            items.splice(2..2, extra);
            material(items)
        };
        for g in [
            // A procedural diffuse map, a matrix cut short, a diffuse colour.
            with(vec![(72, XrValue::Int16(2))]),
            with(vec![(43, XrValue::Real(1.0)), (43, XrValue::Real(0.0))]),
            with(vec![(71, XrValue::Int16(1))]),
            // Channels a record can't hold.
            material(vec![text(100, "AcDbMaterial"), text(1, "ByLayer"), (94, XrValue::Int32(-1))]),
            material(vec![text(100, "AcDbVisualStyle"), text(1, "ByLayer")]),
        ] {
            assert!(encode_material(&mut ObjW::new(V::R2018), &g).is_err(), "{:?}", g.items);
        }
        // AutoCAD's record with its ambient colour method changed, and cut short.
        let mut changed = BYLAYER_2018.to_string();
        changed.replace_range(0..1, "1");
        for bits in [changed.as_str(), &BYLAYER_2018[..300]] {
            let bytes = bytes_of(bits);
            let mut s = Streams {
                ver: V::R2018,
                codepage: 30,
                text: crate::records::text::TextDecoding::default(),
                dat: crate::bits::BitReader::with_bounds(&bytes, 0, bits.len()),
                strs: None,
                hdl: None,
            };
            assert!(decode_material(&mut s).is_err());
        }
    }
}
