//! Perfil ICC de salida para documentos PDF generados por Durero.

pub(super) fn srgb_profile() -> &'static [u8] {
    include_bytes!("icc/sRGB-v2-micro.icc")
}
