use super::*;

pub(crate) unsafe fn category_icon(g: *mut GpGraphics, row: RECT, i: usize, dpi: i32) {
    let px = |v: i32| (v * dpi + 48) / 96;
    let x = row.left + px(10);
    let y = (row.top + row.bottom) / 2 - px(10);
    let blue = (0xff36ccfc, 0xff0062c7);
    let silver = (0xfff2f5f9, 0xff949daa);
    let dark = (0xff848f9e, 0xff475362);
    let mint = (0xff30e4c1, 0xff008f87);
    let warm = (0xffffca47, 0xffe85012);
    let rect = |l, t, r, b, d, (a, z)| unsafe {
        gradient(g, RECT {left:x+px(l), top:y+px(t), right:x+px(r), bottom:y+px(b)}, a, z, px(d), false);
    };
    let poly = |points: &[(i32,i32)], color| unsafe {
        let mut shape = [PointF {X:0.0,Y:0.0}; 10];
        for (point, &(u,v)) in shape.iter_mut().zip(points) {
            point.X = x as f32 + (u*dpi) as f32 / 96.0;
            point.Y = y as f32 + (v*dpi) as f32 / 96.0;
        }
        let mut brush = null_mut();
        if GdipCreateSolidFill(color, &mut brush) == Ok {
            GdipFillPolygon(g, brush.cast(), shape.as_ptr(), points.len() as i32, FillModeAlternate);
            GdipDeleteBrush(brush.cast());
        }
    };
    match i {
        0 => {
            poly(&[(1,10),(10,1),(19,10),(19,19),(13,19),(13,12),(7,12),(7,19),(1,19)], 0xffd5d6d9);
            poly(&[(0,9),(10,0),(20,9),(19,11),(10,3),(1,11)], 0xfff47a17);
        }
        1 => {
            rect(8,14,12,18,1,dark);
            rect(5,18,15,19,1,dark);
            rect(1,3,19,16,2,dark);
            rect(1,3,19,14,2,(0xff58def0,0xff0084be));
        }
        2 => rect(3,0,17,20,14,blue),
        3 => {
            poly(&[(0,7),(4,4),(10,3),(16,4),(20,7),(10,18)],0xff1772bd);
            poly(&[(0,7),(4,4),(10,3),(16,4),(20,7),(17,10),(10,8),(3,10)],0xff40d2f2);
            poly(&[(6,14),(10,12),(14,14),(10,18)],0xff104986);
        }
        4 => {
            poly(&[(6,13),(16,1),(19,0),(18,4),(9,16)],0xffa3adbb);
            poly(&[(5,13),(9,16),(8,19),(0,20),(3,17)],0xffef6b16);
            rect(4,12,10,17,4,warm);
        }
        5 => {
            rect(1,3,9,11,2,silver);
            rect(1,12,9,20,2,dark);
            rect(10,12,18,20,2,dark);
            poly(&[(9,5),(14,0),(20,5),(14,11)],0xff2099eb);
        }
        6 => { rect(5,0,15,10,10,mint); rect(2,12,18,20,8,mint); }
        7 => {
            rect(2,0,20,18,18,blue);
            rect(0,7,13,20,12,silver);
            rect(6,9,7,14,0,dark);
            rect(6,13,10,14,0,dark);
        }
        8 => {
            rect(0,4,20,17,12,silver);
            rect(3,10,9,11,0,dark);
            rect(5,8,6,13,0,dark);
            rect(12,10,14,12,2,blue);
            rect(15,7,17,9,2,blue);
        }
        9 => {
            rect(8,0,13,5,5,blue);
            poly(&[(1,5),(10,7),(19,5),(19,8),(13,10),(12,13),(16,20),(12,20),(10,15),(8,20)],0xff229ce9);
            poly(&[(1,5),(10,7),(10,15),(8,20),(4,20),(8,13),(7,10),(1,8)],0xff229ce9);
        }
        10 => {
            poly(&[(1,3),(10,0),(19,3),(18,12),(15,16),(10,20),(5,16),(2,12)],0xff9ca7b3);
            poly(&[(2,4),(10,1),(10,10),(3,10)],0xffedf2f7);
            poly(&[(10,10),(17,10),(16,13),(10,18)],0xffcad4df);
        }
        11 => rect(0,0,20,20,20,blue),
        _ => {}
    }
}
