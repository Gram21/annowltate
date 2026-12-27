use crate::util::bad;
use annowltate_domain::Result;
use lopdf::{Document, Object, ObjectId};

#[derive(Clone, Copy)]
pub(crate) struct Geometry {
    pub(crate) x0: f32,
    pub(crate) y0: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    rotate: i64,
}

impl Geometry {
    /// `shown` is `[x0, y0, x1, y1]` of the shown box in user space, `rotate` the page /Rotate in degrees.
    pub(crate) fn new(shown: [f32; 4], rotate: i64) -> Self {
        Self {
            x0: shown[0],
            y0: shown[1],
            w: shown[2] - shown[0],
            h: shown[3] - shown[1],
            rotate: rotate.rem_euclid(360) / 90 * 90,
        }
    }

    pub(crate) fn unmap(&self, x: f32, y: f32) -> (f32, f32) {
        match self.rotate {
            90 => (y - self.y0, x - self.x0),
            180 => (self.x0 + self.w - x, y - self.y0),
            270 => (self.y0 + self.h - y, self.x0 + self.w - x),
            _ => (x - self.x0, self.y0 + self.h - y),
        }
    }

    pub(crate) fn map(&self, u: f32, v: f32) -> (f32, f32) {
        match self.rotate {
            90 => (self.x0 + v, self.y0 + u),
            180 => (self.x0 + self.w - u, self.y0 + v),
            270 => (self.x0 + self.w - v, self.y0 + self.h - u),
            _ => (self.x0 + u, self.y0 + self.h - v),
        }
    }

    /// REQ-VIW-250, REQ-VIW-285: a destination point as `(left, top)` from the top-left of the displayed page,
    /// for a user-space point of which only `x` or `y` may be known. On a page turned by 90 or 270 degrees the
    /// displayed vertical comes from `x` and the horizontal from `y`, so `/FitH` names a left there, not a top.
    pub(crate) fn shown_point(&self, x: Option<f32>, y: Option<f32>) -> (Option<f32>, Option<f32>) {
        let turned = matches!(self.rotate, 90 | 270);
        let (width, height) = if turned {
            (self.h, self.w)
        } else {
            (self.w, self.h)
        };
        let (u, v) = self.unmap(x.unwrap_or(self.x0), y.unwrap_or(self.y0));
        let (u_known, v_known) = if turned {
            (y.is_some(), x.is_some())
        } else {
            (x.is_some(), y.is_some())
        };
        (
            u_known.then(|| u.clamp(0.0, width)),
            v_known.then(|| v.clamp(0.0, height)),
        )
    }

    pub(crate) fn user_rect(&self, u: f32, v: f32, w: f32, h: f32) -> [f32; 4] {
        let (a, b) = (self.map(u, v), self.map(u + w, v + h));
        [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
    }

    pub(crate) fn form_matrix(&self, u: f32, v: f32, h: f32) -> [f32; 6] {
        let o = self.map(u, v + h);
        let x = self.map(u + 1.0, v + h);
        let y = self.map(u, v + h - 1.0);
        [x.0 - o.0, x.1 - o.1, y.0 - o.0, y.1 - o.1, o.0, o.1]
    }
}

fn box_of(doc: &Document, o: &Object) -> Result<[f32; 4]> {
    let v: Vec<f32> = doc
        .dereference(o)
        .map_err(bad)?
        .1
        .as_array()
        .map_err(bad)?
        .iter()
        .map(|o| {
            doc.dereference(o)
                .ok()
                .and_then(|(_, o)| o.as_float().ok())
                .ok_or_else(|| bad("page size"))
        })
        .collect::<Result<_>>()?;
    let [a, b, c, d] = <[f32; 4]>::try_from(v).map_err(|_| bad("page size"))?;
    Ok([a.min(c), b.min(d), a.max(c), b.max(d)])
}

pub(crate) fn geometry(doc: &Document, page: ObjectId) -> Result<Geometry> {
    let mut node = page;
    let (mut media, mut crop, mut rotate) = (None, None, None);
    for _ in 0..64 {
        let d = doc.get_dictionary(node).map_err(bad)?;
        media = media.or_else(|| d.get(b"MediaBox").ok().cloned());
        crop = crop.or_else(|| d.get(b"CropBox").ok().cloned());
        rotate = rotate.or_else(|| d.get(b"Rotate").ok().and_then(|r| r.as_i64().ok()));
        match d.get(b"Parent").and_then(Object::as_reference) {
            Ok(p) => node = p,
            Err(_) => break,
        }
    }
    let media = box_of(doc, &media.ok_or_else(|| bad("no page size"))?)?;
    let shown = match crop {
        Some(c) => {
            let c = box_of(doc, &c)?;
            let i = [
                c[0].max(media[0]),
                c[1].max(media[1]),
                c[2].min(media[2]),
                c[3].min(media[3]),
            ];
            if i[2] > i[0] && i[3] > i[1] {
                i
            } else {
                media
            }
        }
        None => media,
    };
    Ok(Geometry::new(shown, rotate.unwrap_or(0)))
}

pub(crate) fn top_left(g: &Geometry, points: &[f32]) -> Option<[f32; 4]> {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for p in points.as_chunks::<2>().0 {
        let (u, v) = g.unmap(p[0], p[1]);
        b = [b[0].min(u), b[1].min(v), b[2].max(u), b[3].max(v)];
    }
    (b[0] <= b[2]).then(|| [b[0], b[1], b[2] - b[0], b[3] - b[1]])
}
