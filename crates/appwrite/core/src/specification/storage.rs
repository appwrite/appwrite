//! Response rules for Storage files and buckets.
use super::{DATETIME, Model, Models};
use serde_json::json;

pub(super) fn register_storage_models(models: &mut Models) {
    let mut model = Model::named("File");
    model.required("$id", "string", "File ID.", "", "5e5ea5c16897e");
    model.required("bucketId", "string", "Bucket ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "File creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "File update date in ISO 8601 format.", "", DATETIME);
    model.required(
        "$permissions",
        "string",
        "File permissions. [Learn more about permissions](https://appwrite.io/docs/permissions).",
        json!([]),
        json!(["read(\"any\")"]),
    );
    model.rules["$permissions"]["array"] = true.into();
    model.required("name", "string", "File name.", "", "Pink.png");
    model.required(
        "folder",
        "string",
        "Virtual folder containing the file, with a trailing slash. Empty for the bucket root.",
        "",
        "photos/2026/",
    );
    model.required(
        "key",
        "string",
        "Full virtual path of the file: the folder followed by the file name.",
        "",
        "photos/2026/Pink.png",
    );
    model.required("signature", "string", "File MD5 signature.", "", "5d529fd02b544198ae075bd57c1762bb");
    model.required("mimeType", "string", "File mime type.", "", "image/png");
    model.required("sizeOriginal", "integer", "File original size in bytes.", 0, 17890);
    model.required(
        "sizeActual",
        "integer",
        "File actual stored size in bytes after compression and/or encryption.",
        0,
        12345,
    );
    model.required("chunksTotal", "integer", "Total number of chunks available", 0, 17890);
    model.required("chunksUploaded", "integer", "Total number of chunks uploaded", 0, 17890);
    model.required("encryption", "boolean", "Whether file contents are encrypted at rest.", false, true);
    model.required("compression", "string", "Compression algorithm used for the file. Will be one of none, [gzip](https://en.wikipedia.org/wiki/Gzip), or [zstd](https://en.wikipedia.org/wiki/Zstd).", "none", "gzip");
    models.insert("file".into(), model);
    let mut model = Model::named("Bucket");
    model.required("$id", "string", "Bucket ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Bucket creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Bucket update date in ISO 8601 format.", "", DATETIME);
    model.required(
        "$permissions",
        "string",
        "Bucket permissions. [Learn more about permissions](https://appwrite.io/docs/permissions).",
        json!([]),
        json!(["read(\"any\")"]),
    );
    model.rules["$permissions"]["array"] = true.into();
    model.required(
        "fileSecurity",
        "boolean",
        "Whether file-level security is enabled. [Learn more about permissions](https://appwrite.io/docs/permissions).",
        false,
        true,
    );
    model.required("name", "string", "Bucket name.", "", "Documents");
    model.required(
        "description",
        "string",
        "Optional description for the bucket.",
        "",
        "Invoices and receipts uploaded by customers.",
    );
    model.required("enabled", "boolean", "Bucket enabled.", true, false);
    model.required(
        "maximumFileSize",
        "integer",
        "Maximum file size supported in bytes. A value of 0 uses the server or plan limit.",
        0,
        100,
    );
    model.required("allowedFileExtensions", "string", "Allowed file extensions.", json!([]), json!(["jpg", "png"]));
    model.rules["allowedFileExtensions"]["array"] = true.into();
    model.required("compression", "string", "Compression algorithm chosen for compression. Will be one of none, [gzip](https://en.wikipedia.org/wiki/Gzip), or [zstd](https://en.wikipedia.org/wiki/Zstd).", "", "gzip");
    model.required("encryption", "boolean", "Bucket is encrypted.", true, false);
    model.required("antivirus", "boolean", "Virus scanning is enabled.", true, false);
    model.required("transformations", "boolean", "Image transformations are enabled.", true, false);
    model.required(
        "stripMetadata",
        "boolean",
        "Metadata such as location, device and capture time is removed from uploaded images.",
        false,
        true,
    );
    model.required("totalSize", "integer", "Total size of this bucket in bytes.", 0, 128);
    models.insert("bucket".into(), model);
}
