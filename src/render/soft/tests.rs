use super::*;

#[test]
fn the_docks_sit_at_their_edges_and_the_windows_panel_is_the_outermost() {
    let mut s = Soft::new(&FontCfg::sized(15.0), 0.88);
    s.set_ui(Ui { status: true, ..Ui::IDLE });
    let (win, body) = ((1000, 640), 640 - TITLE_H as i32 - STATUS_H as i32);
    assert_eq!((s.side_box(win), s.prefs_box(win), s.inset()), (None, None, (0, 0)));
    s.set_docks(Dock { w: 220, left: true }, Dock { w: 372, left: false });
    assert_eq!(s.inset(), (220, 372));
    assert_eq!(s.side_box(win), Some((0, TITLE_H as i32, 220, body)));
    assert_eq!(s.prefs_box(win), Some((628, TITLE_H as i32, 372, body)));
    s.set_docks(Dock { w: 220, left: false }, Dock { w: 372, left: true });
    assert_eq!(s.inset(), (372, 220));
    assert_eq!((s.side_box(win).unwrap().0, s.prefs_box(win).unwrap().0), (780, 0));
    s.set_docks(Dock { w: 200, left: false }, Dock { w: 300, left: false });
    assert_eq!((s.side_box(win).unwrap().0, s.prefs_box(win).unwrap().0, s.inset()), (800, 500, (0, 500)));
    s.set_docks(Dock { w: 200, left: true }, Dock { w: 300, left: true });
    assert_eq!((s.side_box(win).unwrap().0, s.prefs_box(win).unwrap().0, s.inset()), (0, 200, (500, 0)));
    s.set_ui(Ui { status: false, ..Ui::IDLE });
    assert_eq!(s.prefs_box(win).map(|b| b.3), Some(body + STATUS_H as i32));
    s.set_docks(Dock::default(), Dock::default());
    assert_eq!((s.side_box(win), s.prefs_box(win)), (None, None));
}

#[test]
fn the_title_is_centred_between_the_panel_button_and_the_gear() {
    let mut s = Soft::new(&FontCfg::sized(15.0), 0.88);
    let (w, h) = (1000, 700);
    let ink = |s: &mut Soft| {
        let mut fb = vec![0u32; w * h];
        s.begin_frame(&mut fb, w, h, 10, 40, &Fold::default());
        let (ox, oy) = s.origin();
        let mut xs = (usize::MAX, 0);
        for y in oy + 4..oy + TITLE_H - 4 {
            for x in ox + 100..w - ox - 68 {
                if fb[y * w + x] & 0xff > 120 {
                    xs = (xs.0.min(x - ox), xs.1.max(x - ox));
                }
            }
        }
        xs
    };
    s.set_title("arcton", "~/lab/apps/arcton");
    let (a, z) = ink(&mut s);
    let ww = s.window().0;
    let want = (TITLE_X0 + (ww - TITLE_FROM_RIGHT)) as i32 / 2;
    let mid = ((a + z) / 2) as i32;
    assert!((mid - want).abs() <= 8, "the text's middle is {mid}, the part's {want}");
    assert!(a >= TITLE_X0 && z < ww - TITLE_FROM_RIGHT, "{a}..{z} stays inside the part");
    s.set_title(&"x".repeat(200), "");
    let (a, z) = ink(&mut s);
    assert!(a >= TITLE_X0 && z < ww - TITLE_FROM_RIGHT, "{a}..{z} stays inside the part");
}

#[test]
fn changing_the_docks_asks_for_a_whole_frame_and_the_same_docks_do_not() {
    let mut s = Soft::new(&FontCfg::sized(15.0), 0.88);
    let (w, h) = (1000, 700);
    let mut fb = vec![0u32; w * h];
    s.set_docks(Dock { w: 100, left: false }, Dock::default());
    assert!(s.begin_frame(&mut fb, w, h, 10, 40, &Fold::default()), "the first frame is whole");
    assert!(!s.begin_frame(&mut fb, w, h, 10, 40, &Fold::default()));
    s.set_docks(Dock { w: 100, left: false }, Dock::default());
    assert!(!s.begin_frame(&mut fb, w, h, 10, 40, &Fold::default()), "the same docks change nothing");
    s.set_docks(Dock { w: 100, left: false }, Dock { w: 372, left: true });
    assert!(s.begin_frame(&mut fb, w, h, 10, 40, &Fold::default()), "a panel that opens repaints everything");
    assert!(s.prefs_rect().is_some_and(|(x0, y0, x1, y1)| x1 - x0 == 372 && y1 > y0));
}

#[test]
fn rows_are_painted_without_aborting_when_the_panels_leave_the_grid_no_width() {
    let mut s = Soft::new(&FontCfg::sized(15.0), 0.88);
    let (w, h) = (500, 400);
    let mut fb = vec![0u32; w * h];
    s.set_docks(Dock { w: 220, left: true }, Dock { w: 310, left: false });
    assert!(s.workspace(w as u32, h as u32).w < 0);
    s.begin_frame(&mut fb, w, h, 4, 10, &Fold::default());
    s.paint_rows(&mut fb, 0, 2, &[bytemuck::Zeroable::zeroed(); 20]);
    s.set_docks(Dock::default(), Dock::default());
    s.set_layout(&[Slot { rect: Rect::new(10, 40, 3, 100), focus: true, framed: true }]);
    s.begin_frame(&mut fb, w, h, 4, 10, &Fold::default());
    s.paint_rows(&mut fb, 0, 2, &[bytemuck::Zeroable::zeroed(); 20]);
}

#[test]
fn three_equal_coverages_are_the_grey_result() {
    for c in [0, 1, 77, 128, 254, 255] {
        for bg in [[0, 0, 0, 0], [10, 20, 30, 255], [10, 20, 30, 224]] {
            assert_eq!(text_px3([200, 100, 50, 255], bg, [c; 3]), text_px([200, 100, 50, 255], bg, c));
        }
    }
}

#[test]
fn stripes_with_different_coverage_colour_the_edge_and_never_exceed_the_alpha() {
    let p = text_px3([255, 255, 255, 255], [0, 0, 0, 0], [200, 0, 0]);
    assert_eq!((p[0], p[1], p[2]), (200, 0, 0));
    for c in [[0, 90, 255], [255, 0, 3], [17, 130, 255]] {
        let p = text_px3([255, 255, 255, 255], [0, 0, 0, 0], c);
        assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3], "{p:?}");
    }
}

#[test]
fn full_coverage_is_the_foreground() {
    assert_eq!(text_px([200, 100, 50, 255], [0, 0, 0, 0], 255), [200, 100, 50, 255]);
}

#[test]
fn partial_coverage_over_transparent_is_plain_source_over() {
    let p = text_px([255, 255, 255, 255], [0, 0, 0, 0], 128);
    assert_eq!(p, [128, 128, 128, 128]);
}

#[test]
fn no_coverage_over_transparent_is_nothing() {
    assert_eq!(text_px([200, 100, 50, 255], [0, 0, 0, 0], 0)[3], 0);
}

#[test]
fn opaque_background_ignores_coverage_for_alpha() {
    let p = text_px([255, 255, 255, 255], [10, 20, 30, 255], 0);
    assert_eq!(p, [10, 20, 30, 255]);
}

#[test]
fn full_overlay_replaces_and_none_keeps() {
    let dst = [10, 20, 30, 255];
    assert_eq!(overlay(dst, [200, 100, 50, 255], 255), [200, 100, 50, 255]);
    assert_eq!(overlay(dst, [200, 100, 50, 255], 0), dst);
}

#[test]
fn over_an_opaque_source_replaces_and_transparent_keeps() {
    assert_eq!(over([1, 2, 3, 255], 0xff_ff_ff_ff), 0xff_01_02_03);
    let dst = 0xed_0a_14_1e;
    assert_eq!(over([0, 0, 0, 0], dst), dst);
}
