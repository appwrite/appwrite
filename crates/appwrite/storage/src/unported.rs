//! What the Storage routes refuse as not implemented ([`appwrite_core::unported`]): each a
//! preview PHP renders through a part of `Preview/Get.php` this port does not have yet. A
//! process with a fallback has PHP serve it.

use appwrite_core::unported::Reason;

/// Why a preview was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unported {
    /// `gravity=auto`: the focal point comes from the autogravity service.
    Autogravity,
    /// `borderWidth`, `borderRadius`, `opacity`, `rotation` or `background`: a transformation
    /// past a resize, left to PHP until its traffic is measured against PHP output.
    Transformation,
    /// AVIF or HEIC, read or written (`output=auto` included, when the client takes AVIF):
    /// PHP's codecs for them are libheif's, which this build does not link.
    Codec,
    /// A file that is not an image, or one larger than the preview limit: PHP previews the
    /// type's logo instead.
    Logo,
    /// A Cloud preview whose `Cache-Control` the edition may make public
    /// (`cacheControlForStorage`): readable by anyone, not negotiated, without a token.
    PublicCache,
    /// An image past the resolution limits, which PHP's error names by its declared size.
    Resolution,
    /// The plan blocks image transformations (`imageTransformations` = -1): Cloud's billing
    /// answers it.
    Plan,
}

/// Every reason, in declaration order.
pub const ALL: [Unported; 7] = [
    Unported::Autogravity,
    Unported::Transformation,
    Unported::Codec,
    Unported::Logo,
    Unported::PublicCache,
    Unported::Resolution,
    Unported::Plan,
];

impl Reason for Unported {
    fn name(self) -> &'static str {
        match self {
            Unported::Autogravity => "previewAutogravity",
            Unported::Transformation => "previewTransformation",
            Unported::Codec => "previewCodec",
            Unported::Logo => "previewLogo",
            Unported::PublicCache => "previewPublicCache",
            Unported::Resolution => "previewResolution",
            Unported::Plan => "previewPlan",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Unported::Autogravity => "Previews with automatic gravity are not served here yet.",
            Unported::Transformation => "Previews with this transformation are not served here yet.",
            Unported::Codec => "Previews of AVIF or HEIC images are not served here yet.",
            Unported::Logo => "Previews of this file are not served here yet.",
            Unported::PublicCache => "Public previews are not served here yet.",
            Unported::Resolution => "Previews of images past the resolution limits are not served here yet.",
            Unported::Plan => "Previews on this plan are not served here yet.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reasons_are_a_fixed_set_of_names() {
        let names: Vec<&str> = ALL.into_iter().map(Reason::name).collect();
        assert_eq!(
            names,
            [
                "previewAutogravity",
                "previewTransformation",
                "previewCodec",
                "previewLogo",
                "previewPublicCache",
                "previewResolution",
                "previewPlan"
            ]
        );
    }
}
