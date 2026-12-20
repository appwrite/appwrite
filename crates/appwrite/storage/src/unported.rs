//! What the Storage routes refuse as not implemented ([`appwrite_core::unported`]): each a
//! preview PHP renders through a part of `Preview/Get.php` this port does not have yet. A
//! process with a fallback has PHP serve it.

use appwrite_core::unported::Reason;

/// Why a preview was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unported {
    /// AVIF or HEIC input, or HEIC output: PHP's codecs for them are libheif's, which this
    /// build does not link.
    Codec,
    /// The plan blocks image transformations (`imageTransformations` = -1): Cloud's billing
    /// answers it.
    Plan,
}

/// Every reason, in declaration order.
pub const ALL: [Unported; 2] = [Unported::Codec, Unported::Plan];

impl Reason for Unported {
    fn name(self) -> &'static str {
        match self {
            Unported::Codec => "previewCodec",
            Unported::Plan => "previewPlan",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Unported::Codec => "Previews of AVIF or HEIC images are not served here yet.",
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
        assert_eq!(names, ["previewCodec", "previewPlan"]);
    }
}
