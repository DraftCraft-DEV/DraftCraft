//! Units choices for dimension styles: presets that set a style's number format in one pick, the
//! unit mark ("Show units") a style adds after its measurements, and the tolerance method.
//!
//! Everything here reads and writes standard DIMSTYLE variables only (DIMLUNIT, DIMDEC, DIMFRAC,
//! DIMZIN, DIMPOST, DIMLFAC, their alternate-unit twins DIMALTU, DIMALTD, DIMALTZ, DIMAPOST,
//! DIMALTF, and DIMTOL, DIMLIM, DIMTP, DIMTM and DIMGAP), so a drawing saved with them reads
//! the same in any program that reads DWG or DXF.

use crate::{DimStyle, Drawing};

/// Millimetres in one unit of an INSUNITS value: every unit AutoCAD has. `None` for a unitless
/// drawing (0) and for an unknown value. The one table every conversion between units uses.
pub fn insunits_mm(code: i64) -> Option<f64> {
    Some(match code {
        1 => 25.4,
        2 => 304.8,
        3 => 1_609_344.0,
        4 => 1.0,
        5 => 10.0,
        6 => 1000.0,
        7 => 1_000_000.0,
        8 => 2.54e-5,
        9 => 0.0254,
        10 => 914.4,
        11 => 1e-7,
        12 => 1e-6,
        13 => 1e-3,
        14 => 100.0,
        15 => 10_000.0,
        16 => 100_000.0,
        17 => 1e12,
        18 => 1.495_978_707e14,
        19 => 9.460_730_472_580_8e18,
        20 => 3.085_677_581_491_367e19,
        // The US survey units: a foot is 1200/3937 m.
        21 => 1_200_000.0 / 3937.0,
        22 => 100_000.0 / 3937.0,
        23 => 3_600_000.0 / 3937.0,
        24 => 6_336_000_000.0 / 3937.0,
        _ => return None,
    })
}

impl Drawing {
    /// Millimetres per drawing unit: the drawing's insertion units, else millimetres for a
    /// metric drawing and inches for an imperial one.
    pub fn mm_per_unit(&self) -> f64 {
        insunits_mm(self.header.i64("INSUNITS", 0)).unwrap_or(if self.header.i64("MEASUREMENT", 0) == 1 { 1.0 } else { 25.4 })
    }

    /// The drawing's insertion units (INSUNITS) as a block stores them: 0, no unit, for a value
    /// that isn't one.
    pub fn insertion_units(&self) -> u8 {
        u8::try_from(self.header.i64("INSUNITS", 0)).unwrap_or(0)
    }

    /// The factor that keeps a block of insertion units `units` at its true size in this
    /// drawing: 1 when either has no unit.
    pub fn insertion_factor(&self, units: u8) -> f64 {
        let own = self.header.i64("INSUNITS", 0);
        match (insunits_mm(i64::from(units)), insunits_mm(own)) {
            (Some(from), Some(to)) if i64::from(units) != own => from / to,
            _ => 1.0,
        }
    }
}

/// A length unit dimensions can read in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthUnit {
    Inch,
    Foot,
    Millimeter,
    Centimeter,
    Meter,
}

impl LengthUnit {
    /// Every unit, inches first.
    pub const ALL: [LengthUnit; 5] = [LengthUnit::Inch, LengthUnit::Foot, LengthUnit::Millimeter, LengthUnit::Centimeter, LengthUnit::Meter];

    /// The unit an INSUNITS value names, if it is one of these.
    pub fn of_insunits(code: i64) -> Option<LengthUnit> {
        Some(match code {
            1 => LengthUnit::Inch,
            2 => LengthUnit::Foot,
            4 => LengthUnit::Millimeter,
            5 => LengthUnit::Centimeter,
            6 => LengthUnit::Meter,
            _ => return None,
        })
    }

    fn meters(self) -> f64 {
        match self {
            LengthUnit::Inch => 0.0254,
            LengthUnit::Foot => 0.3048,
            LengthUnit::Millimeter => 0.001,
            LengthUnit::Centimeter => 0.01,
            LengthUnit::Meter => 1.0,
        }
    }

    /// How many of `to` one of this unit is: the DIMLFAC (or DIMALTF) that turns it into `to`.
    pub fn factor_to(self, to: LengthUnit) -> f64 {
        self.meters() / to.meters()
    }

    /// The English name the interface shows (translated there): "Millimeters".
    pub fn name(self) -> &'static str {
        match self {
            LengthUnit::Inch => "Inches",
            LengthUnit::Foot => "Feet",
            LengthUnit::Millimeter => "Millimeters",
            LengthUnit::Centimeter => "Centimeters",
            LengthUnit::Meter => "Meters",
        }
    }
}

/// A drawing's length unit as dimensions see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawingUnit {
    /// The unit INSUNITS names, else inches in an imperial drawing and millimeters in a metric
    /// one (MEASUREMENT 1).
    pub unit: LengthUnit,
    /// Whether INSUNITS names it. A unitless drawing (INSUNITS 0, common in DXF files) is in
    /// whatever unit its author drew in, so units presets never convert from it.
    pub known: bool,
}

impl DrawingUnit {
    /// The drawing unit of a header with INSUNITS `insunits` and MEASUREMENT 1 (`metric`).
    pub fn of_header(insunits: i64, metric: bool) -> DrawingUnit {
        match LengthUnit::of_insunits(insunits) {
            Some(unit) => DrawingUnit { unit, known: true },
            None => DrawingUnit { unit: if metric { LengthUnit::Millimeter } else { LengthUnit::Inch }, known: false },
        }
    }
}

impl From<LengthUnit> for DrawingUnit {
    fn from(unit: LengthUnit) -> DrawingUnit {
        DrawingUnit { unit, known: true }
    }
}

/// The unit marks "Show units" adds after the measurement: (mark, the unit it names). Each is
/// written into DIMPOST (DIMAPOST for alternate units) right after `<>`.
pub const UNIT_MARKS: [(&str, LengthUnit); 7] = [
    ("\"", LengthUnit::Inch),
    (" in", LengthUnit::Inch),
    ("'", LengthUnit::Foot),
    (" ft", LengthUnit::Foot),
    (" mm", LengthUnit::Millimeter),
    (" cm", LengthUnit::Centimeter),
    (" m", LengthUnit::Meter),
];

/// The spellings of a unit mark that are recognised at the start of a suffix, longest first,
/// and the mark each one is: `<>mm` shows as ` mm`.
const MARK_FORMS: [(&str, &str); 12] = [
    (" mm", " mm"),
    (" cm", " cm"),
    (" in", " in"),
    (" ft", " ft"),
    (" m", " m"),
    ("mm", " mm"),
    ("cm", " cm"),
    ("in", " in"),
    ("ft", " ft"),
    ("m", " m"),
    ("\"", "\""),
    ("'", "'"),
];

/// Whether DIMLUNIT `unit` (or a DIMALTU value read as one, see [`linear_format_of_alt`])
/// prints its own foot and inch marks: Engineering (3) and Architectural (4).
pub fn format_marks_units(unit: u8) -> bool {
    matches!(unit, 3 | 4)
}

/// The DIMLUNIT format a DIMALTU value draws in: architectural and fractional, stacked or not
/// (4 and 6, 5 and 7), and Windows (8) as decimal.
pub fn linear_format_of_alt(alt_unit: u8) -> u8 {
    match alt_unit {
        6 => 4,
        7 => 5,
        8 => 2,
        u => u,
    }
}

/// The text a DIMPOST template puts before and after the measurement. With no `<>`, all of it
/// goes after.
fn around(post: &str) -> (&str, &str) {
    post.split_once("<>").unwrap_or(("", post))
}

/// The unit mark that starts `suffix`, as (the mark, how many bytes of `suffix` spell it).
fn mark_at(suffix: &str) -> Option<(&'static str, usize)> {
    MARK_FORMS
        .iter()
        .find(|(form, _)| suffix.strip_prefix(form).is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric())))
        .map(|(form, mark)| (*mark, form.len()))
}

/// The unit mark a DIMPOST (or DIMAPOST) template shows right after the measurement, if any:
/// `"<> mm"` and `"<>mm"` give `" mm"`, `"<>\""` gives `"\""`.
pub fn unit_mark(post: &str) -> Option<&'static str> {
    mark_at(around(post).1).map(|(m, _)| m)
}

/// The unit a template's mark names.
pub fn unit_of_mark(post: &str) -> Option<LengthUnit> {
    let m = unit_mark(post)?;
    UNIT_MARKS.iter().find(|(x, _)| *x == m).map(|(_, u)| *u)
}

/// `post` showing `mark` right after the measurement instead of the mark it had (`""` removes
/// it). Text before the measurement and after the mark is kept.
pub fn with_unit_mark(post: &str, mark: &str) -> String {
    let (before, after) = around(post);
    let rest = mark_at(after).map_or(after, |(_, n)| after.get(n..).unwrap_or(""));
    if before.is_empty() && mark.is_empty() && rest.is_empty() { String::new() } else { format!("{before}<>{mark}{rest}") }
}

/// `post` without an inch or foot mark that format `unit` already prints: Architectural and
/// Engineering would otherwise show `5'-6 1/2""`.
pub fn without_doubled_marks(unit: u8, post: &str) -> String {
    match unit_mark(post) {
        Some("\"" | "'" | " in" | " ft") if format_marks_units(unit) => with_unit_mark(post, ""),
        _ => post.to_string(),
    }
}

/// A units preset: the number format, precision, fraction stacking, zero suppression and unit
/// mark a style shows, and the unit its numbers read in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitsPreset {
    /// A stable id for scripts and the `dimstyle` command.
    pub id: &'static str,
    /// The English name the interface shows (translated there).
    pub name: &'static str,
    /// DIMLUNIT (DIMALTU for an alternate-units preset).
    pub unit: u8,
    /// DIMDEC (DIMALTD).
    pub decimals: u8,
    /// DIMZIN (DIMALTZ).
    pub zeros: u8,
    /// The unit mark after the measurement, in DIMPOST (DIMAPOST).
    pub mark: &'static str,
    /// The unit the numbers read in.
    pub reads: LengthUnit,
    /// The drawing unit the scale factor converts from, when the preset says so; otherwise the
    /// drawing's own unit.
    pub from: Option<LengthUnit>,
}

const fn preset(id: &'static str, name: &'static str, unit: u8, decimals: u8, zeros: u8, mark: &'static str, reads: LengthUnit) -> UnitsPreset {
    UnitsPreset { id, name, unit, decimals, zeros, mark, reads, from: None }
}

/// The presets of the Primary Units tab.
pub const PRESETS: &[UnitsPreset] = &[
    preset("architectural", "Architectural", 4, 4, 0, "", LengthUnit::Inch),
    UnitsPreset {
        from: Some(LengthUnit::Millimeter),
        ..preset("architectural-from-mm", "Architectural, from a millimeter drawing", 4, 4, 0, "", LengthUnit::Inch)
    },
    preset("fractional-inches", "Fractional inches", 5, 4, 0, "\"", LengthUnit::Inch),
    preset("decimal-inches", "Decimal inches", 2, 3, 0, " in", LengthUnit::Inch),
    preset("decimal-inches-mark", "Decimal inches", 2, 2, 0, "\"", LengthUnit::Inch),
    preset("feet-decimal-inches", "Feet and decimal inches", 3, 2, 0, "", LengthUnit::Inch),
    preset("decimal-feet", "Decimal feet", 2, 2, 0, "'", LengthUnit::Foot),
    preset("millimeters", "Millimeters", 2, 1, 8, " mm", LengthUnit::Millimeter),
    preset("millimeters-plain", "Millimeters, no unit mark", 2, 0, 8, "", LengthUnit::Millimeter),
    preset("centimeters", "Centimeters", 2, 1, 8, " cm", LengthUnit::Centimeter),
    preset("meters", "Meters", 2, 2, 0, " m", LengthUnit::Meter),
];

/// The presets of the Alternate Units tab (`unit` is a DIMALTU value).
pub const ALT_PRESETS: &[UnitsPreset] = &[
    preset("millimeters", "Millimeters", 2, 1, 8, " mm", LengthUnit::Millimeter),
    preset("millimeters-plain", "Millimeters, no unit mark", 2, 0, 8, "", LengthUnit::Millimeter),
    preset("centimeters", "Centimeters", 2, 1, 8, " cm", LengthUnit::Centimeter),
    preset("meters", "Meters", 2, 3, 8, " m", LengthUnit::Meter),
    preset("decimal-inches", "Decimal inches", 2, 3, 0, " in", LengthUnit::Inch),
    preset("fractional-inches", "Fractional inches", 5, 4, 0, "\"", LengthUnit::Inch),
    preset("architectural", "Architectural", 4, 4, 0, "", LengthUnit::Inch),
];

/// The primary preset with this id.
pub fn preset_by_id(id: &str) -> Option<&'static UnitsPreset> {
    PRESETS.iter().find(|p| p.id.eq_ignore_ascii_case(id.trim()))
}

/// The alternate-units preset with this id.
pub fn alt_preset_by_id(id: &str) -> Option<&'static UnitsPreset> {
    ALT_PRESETS.iter().find(|p| p.id.eq_ignore_ascii_case(id.trim()))
}

/// Whether two scale factors are the same, to a part in a million.
fn same_factor(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0)
}

/// The unit a style's measurements read in, in a drawing whose length unit is `drawing`:
/// inches for the feet-and-inch formats, the unit its mark names, else the unit its scale
/// factor converts the drawing's units into (the drawing's own when it is 1; in a unitless
/// drawing, the unit MEASUREMENT suggests).
pub fn reads_in(st: &DimStyle, drawing: impl Into<DrawingUnit>) -> LengthUnit {
    let drawing = drawing.into().unit;
    if format_marks_units(st.linear_unit) {
        return LengthUnit::Inch;
    }
    if let Some(u) = unit_of_mark(&st.post) {
        return u;
    }
    LengthUnit::ALL.into_iter().find(|u| same_factor(drawing.factor_to(*u), st.linear_factor)).unwrap_or(drawing)
}

impl UnitsPreset {
    /// DIMLFAC for this preset in a drawing whose length unit is `drawing`: what turns the
    /// drawing's unit into the one the preset reads in, and 1 (no conversion) in a unitless
    /// drawing unless the preset names the unit it converts from.
    pub fn linear_factor(&self, drawing: impl Into<DrawingUnit>) -> f64 {
        let drawing = drawing.into();
        match self.from {
            Some(from) => from.factor_to(self.reads),
            None if drawing.known => drawing.unit.factor_to(self.reads),
            None => 1.0,
        }
    }

    /// Give `st` this preset's primary units. Text around the measurement other than its unit
    /// mark is kept.
    pub fn apply(&self, st: &mut DimStyle, drawing: impl Into<DrawingUnit>) {
        let drawing = drawing.into();
        st.linear_unit = self.unit;
        st.decimals = self.decimals;
        st.fraction_format = 0;
        st.zero_suppression = self.zeros;
        st.post = with_unit_mark(&st.post, self.mark);
        st.linear_factor = self.linear_factor(drawing);
    }

    /// Whether `st`'s primary units are this preset's.
    pub fn matches(&self, st: &DimStyle, drawing: impl Into<DrawingUnit>) -> bool {
        let drawing = drawing.into();
        st.linear_unit == self.unit
            && st.decimals == self.decimals
            && (st.fraction_format == 0 || !matches!(self.unit, 4 | 5))
            && st.zero_suppression == self.zeros
            && unit_mark(&st.post).unwrap_or("") == self.mark
            && same_factor(st.linear_factor, self.linear_factor(drawing))
    }

    /// Give `st` this preset's alternate units (and turn them on). The multiplier converts what
    /// the primary units read in into this preset's unit.
    pub fn apply_alt(&self, st: &mut DimStyle, drawing: impl Into<DrawingUnit>) {
        let drawing = drawing.into();
        st.alt = true;
        st.alt_unit = self.unit;
        st.alt_decimals = self.decimals;
        st.alt_zero_suppression = self.zeros;
        st.alt_post = with_unit_mark(&st.alt_post, self.mark);
        st.alt_factor = reads_in(st, drawing).factor_to(self.reads);
    }

    /// Whether `st`'s alternate units are this preset's.
    pub fn matches_alt(&self, st: &DimStyle, drawing: impl Into<DrawingUnit>) -> bool {
        let drawing = drawing.into();
        st.alt_unit == self.unit
            && st.alt_decimals == self.decimals
            && st.alt_zero_suppression == self.zeros
            && unit_mark(&st.alt_post).unwrap_or("") == self.mark
            && same_factor(st.alt_factor, reads_in(st, drawing).factor_to(self.reads))
    }
}

/// The unit a style's scale factor turns the drawing's units into, if it is one of
/// [`LengthUnit::ALL`]: inches for DIMLFAC 25.4⁻¹ in a millimeter drawing. None in a unitless drawing,
/// whose unit is not known.
pub fn scaled_unit(st: &DimStyle, drawing: impl Into<DrawingUnit>) -> Option<LengthUnit> {
    let drawing = drawing.into();
    if !drawing.known {
        return None;
    }
    let drawing = drawing.unit;
    LengthUnit::ALL.into_iter().find(|u| same_factor(drawing.factor_to(*u), st.linear_factor))
}

/// The unit a style's alternate-units multiplier (DIMALTF) turns what its primary units read in
/// ([`reads_in`]) into, if it is one of [`LengthUnit::ALL`].
pub fn alt_scaled_unit(st: &DimStyle, drawing: impl Into<DrawingUnit>) -> Option<LengthUnit> {
    let from = reads_in(st, drawing);
    LengthUnit::ALL.into_iter().find(|u| same_factor(from.factor_to(*u), st.alt_factor))
}

/// How precision `n` (DIMDEC, or DIMALTD read through [`linear_format_of_alt`]) reads in
/// DIMLUNIT format `unit`, as a sample of that format: `0'-0 1/16"` (Architectural),
/// `0'-0.00"` (Engineering), `0 1/16` (Fractional), `0.00` (Decimal), `0.00E+01` (Scientific).
pub fn linear_precision_label(unit: u8, n: u8) -> String {
    let n = n.min(8);
    let digits = if n == 0 { "0".to_string() } else { format!("0.{}", "0".repeat(usize::from(n))) };
    let fraction = if n == 0 { String::new() } else { format!(" 1/{}", 1_u32 << n) };
    match unit {
        1 => format!("{digits}E+01"),
        3 => format!("0'-{digits}\""),
        4 => format!("0'-0{fraction}\""),
        5 => format!("0{fraction}"),
        _ => digits,
    }
}

/// The precisions worth offering for angular format `unit` (DIMAUNIT): every one, except
/// degrees, minutes and seconds, which shows whole degrees, minutes or seconds.
pub fn angular_precisions(unit: u8) -> &'static [u8] {
    if unit == 1 { &[0, 1, 3] } else { &[0, 1, 2, 3, 4, 5, 6, 7, 8] }
}

/// How precision `n` (DIMADEC) reads in angular format `unit` (DIMAUNIT): `0.00°`, `0°00'`,
/// `0.00g`, `0.00r`.
pub fn angular_precision_label(unit: u8, n: u8) -> String {
    let n = n.min(8);
    let digits = if n == 0 { "0".to_string() } else { format!("0.{}", "0".repeat(usize::from(n))) };
    match unit {
        1 => match n {
            0 => "0°".into(),
            1 | 2 => "0°00'".into(),
            _ => "0°00'00\"".into(),
        },
        2 => format!("{digits}g"),
        3 => format!("{digits}r"),
        _ => format!("{digits}°"),
    }
}

/// Where dimension text lines up: the Text tab's alignment, from DIMTIH and DIMTOH.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlignment {
    /// Always horizontal (DIMTIH and DIMTOH on).
    Horizontal,
    /// Along the dimension line (both off).
    Aligned,
    /// Along the dimension line between the extension lines, horizontal outside them (DIMTIH
    /// off, DIMTOH on): the ISO standard.
    Iso,
}

impl TextAlignment {
    /// Every alignment, in the order the interface lists them.
    pub const ALL: [TextAlignment; 3] = [TextAlignment::Horizontal, TextAlignment::Aligned, TextAlignment::Iso];

    /// The English name the interface shows (translated there).
    pub fn name(self) -> &'static str {
        match self {
            TextAlignment::Horizontal => "Always horizontal",
            TextAlignment::Aligned => "Along the dimension line",
            TextAlignment::Iso => "ISO (aligned inside, horizontal outside)",
        }
    }

    /// (DIMTIH, DIMTOH).
    pub fn flags(self) -> (bool, bool) {
        match self {
            TextAlignment::Horizontal => (true, true),
            TextAlignment::Aligned => (false, false),
            TextAlignment::Iso => (false, true),
        }
    }

    /// The alignment a style's DIMTIH and DIMTOH make, if they make one of these (horizontal
    /// inside and aligned outside makes none).
    pub fn of(st: &DimStyle) -> Option<TextAlignment> {
        TextAlignment::ALL.into_iter().find(|a| a.flags() == (st.text_inside_horizontal, st.text_outside_horizontal))
    }

    /// Give `st` this alignment.
    pub fn apply(self, st: &mut DimStyle) {
        (st.text_inside_horizontal, st.text_outside_horizontal) = self.flags();
    }
}

/// The primary preset `st` matches, if any.
pub fn matching_preset(st: &DimStyle, drawing: impl Into<DrawingUnit>) -> Option<&'static UnitsPreset> {
    let drawing = drawing.into();
    PRESETS.iter().find(|p| p.matches(st, drawing))
}

/// The alternate-units preset `st` matches, if any.
pub fn matching_alt_preset(st: &DimStyle, drawing: impl Into<DrawingUnit>) -> Option<&'static UnitsPreset> {
    let drawing = drawing.into();
    ALT_PRESETS.iter().find(|p| p.matches_alt(st, drawing))
}

/// How a style shows tolerances: the Tolerances tab's Method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToleranceMethod {
    /// No tolerance.
    None,
    /// ± one value (DIMTOL on, DIMTP equal to DIMTM).
    Symmetrical,
    /// A plus and a minus value (DIMTOL on).
    Deviation,
    /// The largest and smallest size, one above the other (DIMLIM on).
    Limits,
    /// A box around the measurement (a negative DIMGAP).
    Basic,
}

impl ToleranceMethod {
    /// Every method, in the order the interface lists them.
    pub const ALL: [ToleranceMethod; 5] =
        [ToleranceMethod::None, ToleranceMethod::Symmetrical, ToleranceMethod::Deviation, ToleranceMethod::Limits, ToleranceMethod::Basic];

    /// The id scripts use: `none`, `symmetrical`, `deviation`, `limits`, `basic`.
    pub fn id(self) -> &'static str {
        match self {
            ToleranceMethod::None => "none",
            ToleranceMethod::Symmetrical => "symmetrical",
            ToleranceMethod::Deviation => "deviation",
            ToleranceMethod::Limits => "limits",
            ToleranceMethod::Basic => "basic",
        }
    }

    /// The method an id names (any case).
    pub fn from_id(id: &str) -> Option<ToleranceMethod> {
        ToleranceMethod::ALL.into_iter().find(|m| m.id().eq_ignore_ascii_case(id.trim()))
    }

    /// The English name the interface shows (translated there).
    pub fn name(self) -> &'static str {
        match self {
            ToleranceMethod::None => "None",
            ToleranceMethod::Symmetrical => "Symmetrical",
            ToleranceMethod::Deviation => "Deviation",
            ToleranceMethod::Limits => "Upper and lower limits",
            ToleranceMethod::Basic => "Basic",
        }
    }
}

impl DimStyle {
    /// How this style shows tolerances.
    pub fn tolerance_method(&self) -> ToleranceMethod {
        if self.limits {
            ToleranceMethod::Limits
        } else if self.tolerance {
            if (self.tol_plus - self.tol_minus).abs() < 1e-12 { ToleranceMethod::Symmetrical } else { ToleranceMethod::Deviation }
        } else if self.text_gap < 0.0 {
            ToleranceMethod::Basic
        } else {
            ToleranceMethod::None
        }
    }

    /// Show tolerances by `method`. Symmetrical makes the lower value the upper one; Basic draws
    /// the box with a negative text gap, and every other method a positive one.
    pub fn set_tolerance_method(&mut self, method: ToleranceMethod) {
        self.tolerance = matches!(method, ToleranceMethod::Symmetrical | ToleranceMethod::Deviation);
        self.limits = method == ToleranceMethod::Limits;
        if method == ToleranceMethod::Symmetrical {
            self.tol_minus = self.tol_plus;
        }
        self.text_gap = if method == ToleranceMethod::Basic { -self.text_gap.abs() } else { self.text_gap.abs() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_marks_are_found_set_and_removed() {
        assert_eq!(unit_mark("<>\""), Some("\""));
        assert_eq!(unit_mark("\""), Some("\""));
        assert_eq!(unit_mark("<> mm"), Some(" mm"));
        assert_eq!(unit_mark("<>mm"), Some(" mm"));
        assert_eq!(unit_mark("<> m"), Some(" m"));
        assert_eq!(unit_mark("<> max."), None, "a word that starts like a unit is not one");
        assert_eq!(unit_mark("<> inch"), None);
        assert_eq!(unit_mark("R<>"), None);
        assert_eq!(unit_mark(""), None);
        assert_eq!(with_unit_mark("", " mm"), "<> mm");
        assert_eq!(with_unit_mark("<>\"", " mm"), "<> mm");
        assert_eq!(with_unit_mark("<>mm TYP.", " cm"), "<> cm TYP.");
        assert_eq!(with_unit_mark("R<> typ.", "\""), "R<>\" typ.");
        assert_eq!(with_unit_mark("<> mm", ""), "");
        assert_eq!(with_unit_mark("\"", ""), "", "a template with no <> is all suffix");
        assert_eq!(with_unit_mark("Approx. <> m", ""), "Approx. <>");
        assert_eq!(unit_of_mark("<> ft"), Some(LengthUnit::Foot));
    }

    #[test]
    fn feet_and_inch_formats_never_get_a_second_mark() {
        assert_eq!(without_doubled_marks(4, "<>\""), "");
        assert_eq!(without_doubled_marks(3, "<>'"), "");
        assert_eq!(without_doubled_marks(4, "<> in TYP."), "<> TYP.");
        assert_eq!(without_doubled_marks(4, "<> mm"), "<> mm", "only the marks the format prints are dropped");
        assert_eq!(without_doubled_marks(2, "<>\""), "<>\"");
        assert_eq!(linear_format_of_alt(6), 4);
        assert!(format_marks_units(linear_format_of_alt(6)));
    }

    #[test]
    fn factors_convert_between_units() {
        assert!((LengthUnit::Millimeter.factor_to(LengthUnit::Inch) - 1.0 / 25.4).abs() < 1e-12);
        assert!((LengthUnit::Inch.factor_to(LengthUnit::Millimeter) - 25.4).abs() < 1e-12);
        assert!((LengthUnit::Foot.factor_to(LengthUnit::Inch) - 12.0).abs() < 1e-12);
        assert_eq!(DrawingUnit::of_header(0, true), DrawingUnit { unit: LengthUnit::Millimeter, known: false });
        assert_eq!(DrawingUnit::of_header(0, false), DrawingUnit { unit: LengthUnit::Inch, known: false });
        assert_eq!(DrawingUnit::of_header(5, false), LengthUnit::Centimeter.into());
    }

    #[test]
    fn a_preset_sets_the_format_in_one_pick_and_is_recognised() {
        let mut st = DimStyle::default();
        assert!(matching_preset(&st, LengthUnit::Inch).is_none(), "4 decimals with no mark is no preset");
        let arch = preset_by_id("architectural").unwrap();
        arch.apply(&mut st, LengthUnit::Inch);
        assert_eq!((st.linear_unit, st.decimals, st.fraction_format, st.zero_suppression), (4, 4, 0, 0));
        assert_eq!(st.linear_factor, 1.0);
        assert_eq!(matching_preset(&st, LengthUnit::Inch).map(|p| p.id), Some("architectural"));
        // In a millimeter drawing the scale factor turns millimeters into inches.
        arch.apply(&mut st, LengthUnit::Millimeter);
        assert!((st.linear_factor - 1.0 / 25.4).abs() < 1e-12);
        assert_eq!(matching_preset(&st, LengthUnit::Millimeter).map(|p| p.id), Some("architectural"));
        // "From a millimeter drawing" sets it whatever the drawing says.
        let from_mm = preset_by_id("architectural-from-mm").unwrap();
        from_mm.apply(&mut st, LengthUnit::Inch);
        assert!((st.linear_factor - 1.0 / 25.4).abs() < 1e-12);
        assert_eq!(matching_preset(&st, LengthUnit::Inch).map(|p| p.id), Some("architectural-from-mm"));
        // Millimeters in an inch drawing: 25.4 and the mark.
        st.post = "R<> TYP.".into();
        let mm = preset_by_id("millimeters").unwrap();
        mm.apply(&mut st, LengthUnit::Inch);
        assert_eq!((st.linear_unit, st.decimals, st.zero_suppression), (2, 1, 8));
        assert_eq!(st.post, "R<> mm TYP.", "the rest of the template is kept");
        assert!((st.linear_factor - 25.4).abs() < 1e-12);
        assert_eq!(reads_in(&st, LengthUnit::Inch), LengthUnit::Millimeter);
        // A change by hand makes it custom.
        st.decimals = 3;
        assert!(matching_preset(&st, LengthUnit::Inch).is_none());
        // Every preset is recognised after it is applied, in every drawing unit.
        for drawing in LengthUnit::ALL {
            for p in PRESETS {
                let mut st = DimStyle::default();
                p.apply(&mut st, drawing);
                assert!(p.matches(&st, drawing), "{} in {drawing:?}", p.id);
            }
            for p in ALT_PRESETS {
                let mut st = DimStyle::default();
                p.apply_alt(&mut st, drawing);
                assert!(st.alt && p.matches_alt(&st, drawing), "alternate {} in {drawing:?}", p.id);
            }
        }
    }

    #[test]
    fn a_unitless_drawing_is_never_converted() {
        // INSUNITS 0: the drawing's numbers may be millimeters even in an imperial template.
        for metric in [false, true] {
            let drawing = DrawingUnit::of_header(0, metric);
            for p in PRESETS {
                let mut st = DimStyle::default();
                p.apply(&mut st, drawing);
                let want = p.from.map_or(1.0, |f| f.factor_to(p.reads));
                assert!((st.linear_factor - want).abs() < 1e-12, "{} (metric {metric}): {}", p.id, st.linear_factor);
                assert!(p.matches(&st, drawing), "{} is recognised", p.id);
            }
            assert_eq!(scaled_unit(&DimStyle::default(), drawing), None, "the unit is not known");
        }
        let mut st = DimStyle::default();
        preset_by_id("millimeters").unwrap().apply(&mut st, DrawingUnit::of_header(0, false));
        assert_eq!((st.linear_factor, st.post.as_str()), (1.0, "<> mm"));
    }

    #[test]
    fn alternate_presets_convert_from_what_the_primary_units_read() {
        let mut st = DimStyle::default();
        let (arch, mm) = (preset_by_id("architectural").unwrap(), alt_preset_by_id("millimeters").unwrap());
        arch.apply(&mut st, LengthUnit::Millimeter);
        mm.apply_alt(&mut st, LengthUnit::Millimeter);
        // Primary reads inches (from a mm drawing), so the alternate multiplier is 25.4.
        assert!((st.alt_factor - 25.4).abs() < 1e-12, "{}", st.alt_factor);
        assert_eq!(st.alt_post, "<> mm");
        let inch = alt_preset_by_id("fractional-inches").unwrap();
        let metric = preset_by_id("millimeters").unwrap();
        let mut st = DimStyle::default();
        metric.apply(&mut st, LengthUnit::Millimeter);
        inch.apply_alt(&mut st, LengthUnit::Millimeter);
        assert!((st.alt_factor - 1.0 / 25.4).abs() < 1e-12);
        assert_eq!((st.alt_unit, st.alt_decimals, st.alt_post.as_str()), (5, 4, "<>\""));
    }

    #[test]
    fn precision_lists_read_in_the_chosen_format() {
        assert_eq!(linear_precision_label(4, 4), "0'-0 1/16\"");
        assert_eq!(linear_precision_label(4, 0), "0'-0\"");
        assert_eq!(linear_precision_label(3, 2), "0'-0.00\"");
        assert_eq!(linear_precision_label(5, 4), "0 1/16");
        assert_eq!(linear_precision_label(5, 200), "0 1/256");
        assert_eq!(linear_precision_label(2, 2), "0.00");
        assert_eq!(linear_precision_label(6, 0), "0");
        assert_eq!(linear_precision_label(1, 2), "0.00E+01");
        // Alternate units read DIMALTU 6 (architectural, not stacked) as architectural.
        assert_eq!(linear_precision_label(linear_format_of_alt(6), 3), "0'-0 1/8\"");
        assert_eq!(angular_precision_label(0, 2), "0.00°");
        assert_eq!(angular_precision_label(1, 0), "0°");
        assert_eq!(angular_precision_label(1, 2), "0°00'");
        assert_eq!(angular_precision_label(1, 4), "0°00'00\"");
        assert_eq!(angular_precision_label(2, 1), "0.0g");
        assert_eq!(angular_precision_label(3, 3), "0.000r");
        // Degrees, minutes and seconds offer one precision for each label it shows.
        let dms: Vec<String> = angular_precisions(1).iter().map(|n| angular_precision_label(1, *n)).collect();
        assert_eq!(dms, ["0°", "0°00'", "0°00'00\""]);
        assert_eq!(angular_precisions(0).len(), 9);
    }

    #[test]
    fn text_alignment_reads_and_writes_dimtih_and_dimtoh() {
        let mut st = DimStyle::default();
        for a in TextAlignment::ALL {
            a.apply(&mut st);
            assert_eq!(TextAlignment::of(&st), Some(a));
        }
        TextAlignment::Iso.apply(&mut st);
        assert!(!st.text_inside_horizontal && st.text_outside_horizontal);
        (st.text_inside_horizontal, st.text_outside_horizontal) = (true, false);
        assert_eq!(TextAlignment::of(&st), None, "horizontal inside, aligned outside is none of them");
    }

    #[test]
    fn the_scale_factor_names_the_unit_it_converts_into() {
        let mut st = DimStyle::default();
        assert_eq!(scaled_unit(&st, LengthUnit::Millimeter), Some(LengthUnit::Millimeter));
        st.linear_factor = 1.0 / 25.4;
        assert_eq!(scaled_unit(&st, LengthUnit::Millimeter), Some(LengthUnit::Inch));
        st.linear_factor = 2.0;
        assert_eq!(scaled_unit(&st, LengthUnit::Millimeter), None);
    }

    #[test]
    fn tolerance_methods_read_and_write_standard_variables() {
        let mut st = DimStyle { tol_plus: 0.1, tol_minus: 0.05, ..DimStyle::default() };
        assert_eq!(st.tolerance_method(), ToleranceMethod::None);
        st.set_tolerance_method(ToleranceMethod::Deviation);
        assert!(st.tolerance && !st.limits);
        assert_eq!(st.tolerance_method(), ToleranceMethod::Deviation);
        st.set_tolerance_method(ToleranceMethod::Limits);
        assert!(!st.tolerance && st.limits);
        assert_eq!(st.tolerance_method(), ToleranceMethod::Limits);
        st.set_tolerance_method(ToleranceMethod::Basic);
        assert!(!st.tolerance && !st.limits && st.text_gap < 0.0);
        assert_eq!(st.tolerance_method(), ToleranceMethod::Basic);
        st.set_tolerance_method(ToleranceMethod::Symmetrical);
        assert!(st.text_gap > 0.0 && st.tolerance);
        assert_eq!(st.tol_minus, st.tol_plus);
        assert_eq!(st.tolerance_method(), ToleranceMethod::Symmetrical);
        st.set_tolerance_method(ToleranceMethod::None);
        assert_eq!(st.tolerance_method(), ToleranceMethod::None);
        for m in ToleranceMethod::ALL {
            assert_eq!(ToleranceMethod::from_id(m.id()), Some(m));
        }
        assert_eq!(ToleranceMethod::from_id("LIMITS"), Some(ToleranceMethod::Limits));
        assert_eq!(ToleranceMethod::from_id("both"), None);
    }
}
