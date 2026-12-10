//! 顶栏与字标共用的品牌图像。

use gpui::*;

use crate::assets::LOGO;

pub(crate) fn image(side: Pixels, window: &Window) -> Img {
    let physical_side = (f32::from(side) * window.scale_factor()).round() as u32;
    img(format!("{LOGO}#{physical_side}"))
        .size(side)
        .flex_shrink_0()
}
