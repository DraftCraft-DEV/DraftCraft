//! #1667: a layout whose page setup plots a window (DXF plot type 4) lost the window corners
//! (groups 48, 49, 140, 141) on save: they were written as zero.

use draftcraft_doc::{Drawing, Layout, PageSetup};
use draftcraft_io::{read, write_dxf};

#[test]
fn plot_window_corners_round_trip_through_dxf() {
    let mut d = Drawing::new_metric();
    let mut l = Layout::new("WIN", 3);
    l.page = PageSetup {
        width_mm: 297.0,
        height_mm: 420.0,
        margins_mm: [0.0; 4],
        plot_area: "window".into(),
        plot_window: [0.0, -297.0, 420.0, 0.0],
        ..PageSetup::default()
    };
    d.layouts.push(l);

    let back = read(write_dxf(&d).as_bytes(), "win.dxf").unwrap();
    let page = &back.layouts.iter().find(|l| l.name == "WIN").unwrap().page;
    assert_eq!(page.plot_area, "window");
    assert_eq!(page.plot_window, [0.0, -297.0, 420.0, 0.0]);
}

/// A layout's page setup with each plot area a layout plots (DXF plot type, group 74), centred
/// or not (plot layout flag 4), with a plot offset (groups 46 and 47, mm).
fn layout_with(area: &str, center: bool, offset: [f64; 2]) -> Drawing {
    let mut d = Drawing::new_metric();
    let mut l = Layout::new("AREA", 3);
    l.page = PageSetup {
        width_mm: 297.0,
        height_mm: 210.0,
        landscape: true,
        margins_mm: [5.0; 4],
        plot_area: area.into(),
        plot_window: [10.0, 20.0, 110.0, 70.0],
        center,
        plot_offset_mm: offset,
        ..PageSetup::default()
    };
    d.layouts.push(l);
    d
}

const AREAS: [&str; 4] = ["layout", "extents", "display", "window"];

fn assert_page(back: &Drawing, area: &str, center: bool, offset: [f64; 2], how: &str) {
    let page = &back.layouts.iter().find(|l| l.name == "AREA").unwrap().page;
    assert_eq!(page.plot_area, area, "{how}: plot type");
    assert_eq!(page.center, center, "{how} {area}: centred");
    assert_eq!(page.plot_offset_mm, offset, "{how} {area}: plot offset");
    if area == "window" || area == "display" {
        assert_eq!(page.plot_window, [10.0, 20.0, 110.0, 70.0], "{how} {area}: window corners");
    }
}

#[test]
fn plot_type_centring_and_offset_round_trip_through_dxf() {
    for area in AREAS {
        for (center, offset) in [(true, [0.0, 0.0]), (false, [12.5, -7.25])] {
            let d = layout_with(area, center, offset);
            let back = read(write_dxf(&d).as_bytes(), "area.dxf").unwrap();
            assert_page(&back, area, center, offset, "DXF");
        }
    }
}

#[test]
fn plot_type_centring_and_offset_round_trip_through_dwg() {
    use draftcraft_io::{DwgReader, Version, read_dwg_with, write_dwg_own};
    for area in AREAS {
        for (center, offset) in [(true, [0.0, 0.0]), (false, [12.5, -7.25])] {
            let d = layout_with(area, center, offset);
            let (dwg, _unwritten) = write_dwg_own(&d, Version::R2018).unwrap();
            let back = read_dwg_with(&dwg, DwgReader::Direct).unwrap();
            assert_page(&back, area, center, offset, "DWG");
        }
    }
}

/// Plot offsets that are not finite or past 100 m are written, and read, as none.
#[test]
fn a_hostile_plot_offset_is_written_as_none() {
    let d = layout_with("window", false, [f64::NAN, 1e300]);
    let text = write_dxf(&d);
    let back = read(text.as_bytes(), "area.dxf").unwrap();
    assert_page(&back, "window", false, [0.0, 0.0], "DXF");
}
