use engine::compose::{self, Plan};
use engine::config::{self, Raw};
use engine::edit::{Blur, Edit};

fn plan(rect: (i64, i64, i64, i64)) -> Plan {
    let base = ((rect.2 - rect.0) as u32, (rect.3 - rect.1) as u32);
    Plan { rect, base, size: base, at: (0, 0), ext_box: None, outline: 2, backing: 0, margin: 24, scale: 1.0 }
}

fn edit(format: &str, size: &str) -> Edit {
    let mut raw = Raw::default();
    for (k, v) in [("format", format), ("size", size), ("text_scale", "1.5"), ("outline", "2"), ("margin", "24")] {
        raw.set(k, v);
    }
    Edit::new(&config::parse_config(&raw).unwrap(), &[])
}

#[test]
fn trim_cuts_the_frame_but_keeps_format_and_text() {
    for (format, size) in [("full", "native"), ("square", "native"), ("square", "fhd"), ("4:5", "native")] {
        let whole = edit(format, size);
        let mut cut = whole.clone();
        cut.trim = Some([0.0, 0.0, 1.0, 0.7]);
        let (p0, p1) = (compose::plan((2560, 1440), &whole, None), compose::plan((2560, 1440), &cut, None));
        assert_eq!((p1.scale, p1.margin, p1.outline), (p0.scale, p0.margin, p0.outline), "{format} {size}: text changed");
        assert_eq!(p1.base.0, p0.base.0, "{format} {size}: width changed");
        assert!(p1.base.1.abs_diff((p0.base.1 as f64 * 0.7).round() as u32) <= 1, "{format} {size}: {:?} from {:?}", p1.base, p0.base);
        assert_eq!((p1.rect.0, p1.rect.1, p1.rect.2), (p0.rect.0, p0.rect.1, p0.rect.2));
        assert_eq!(cut.format, format);
    }
}

#[test]
fn blurs_stay_on_the_same_spot_after_crop() {
    let from = plan((560, 0, 2000, 1440));
    let to = plan((560, 200, 2000, 1100));
    let b = Blur { x: 0.25, y: 0.5, w: 0.1, h: 0.1, ..serde_json::from_str(r#"{"x":0,"y":0,"w":0,"h":0}"#).unwrap() };
    let m = compose::moved_blurs(&[b], &from, &to).remove(0);
    assert_eq!((m.x, m.w), (0.25, 0.1));
    assert!((m.y - 520.0 / 900.0).abs() < 1e-4 && (m.h - 144.0 / 900.0).abs() < 1e-4, "{m:?}");
}
