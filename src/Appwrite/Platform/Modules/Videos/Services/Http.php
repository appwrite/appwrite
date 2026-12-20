<?php

namespace Appwrite\Platform\Modules\Videos\Services;

use Appwrite\Platform\Modules\Videos\Http\Init;
use Appwrite\Platform\Modules\Videos\Http\Videos\Captions\Create as CreateCaption;
use Appwrite\Platform\Modules\Videos\Http\Videos\Captions\Delete as DeleteCaption;
use Appwrite\Platform\Modules\Videos\Http\Videos\Captions\Update as UpdateCaption;
use Appwrite\Platform\Modules\Videos\Http\Videos\Captions\XList as ListCaptions;
use Appwrite\Platform\Modules\Videos\Http\Videos\Codecs\XList as ListCodecs;
use Appwrite\Platform\Modules\Videos\Http\Videos\Create as CreateVideo;
use Appwrite\Platform\Modules\Videos\Http\Videos\Delete as DeleteVideo;
use Appwrite\Platform\Modules\Videos\Http\Videos\Get as GetVideo;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Captions\Manifest\Get as GetCaptionManifest;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Captions\Segments\Get as GetCaptionSegment;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\CMAF\DASH\Manifest\Get as GetCmafDashManifest;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\CMAF\HLS\Manifest\Get as GetCmafHlsManifest;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\CMAF\Renditions\Streams\Manifest\Get as GetCmafStreamManifest;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\DASH\Manifest\Get as GetDashManifest;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\HLS\Manifest\Get as GetHlsManifest;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Licenses\ClearKey\Create as CreateClearKeyLicense;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Licenses\FairPlay\Certificate\Get as GetFairPlayCertificate;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Licenses\FairPlay\Create as CreateFairPlayLicense;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Licenses\PlayReady\Create as CreatePlayReadyLicense;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Licenses\Widevine\Create as CreateWidevineLicense;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Renditions\Segments\Get as GetSegment;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Renditions\Streams\Manifest\Get as GetStreamManifest;
use Appwrite\Platform\Modules\Videos\Http\Videos\Renditions\Create as CreateRendition;
use Appwrite\Platform\Modules\Videos\Http\Videos\Renditions\Delete as DeleteRendition;
use Appwrite\Platform\Modules\Videos\Http\Videos\Renditions\Get as GetRendition;
use Appwrite\Platform\Modules\Videos\Http\Videos\Renditions\XList as ListRenditions;
use Appwrite\Platform\Modules\Videos\Http\Videos\Thumbnails\Get as GetThumbnail;
use Appwrite\Platform\Modules\Videos\Http\Videos\Timelines\Get as GetTimelines;
use Appwrite\Platform\Modules\Videos\Http\Videos\Update as UpdateVideo;
use Appwrite\Platform\Modules\Videos\Http\Videos\XList as ListVideos;
use Utopia\Platform\Service;

class Http extends Service
{
    public function __construct()
    {
        $this->type = Service::TYPE_HTTP;

        $this->addAction('init', Init::class);

        // Videos
        $this->addAction('createVideo', CreateVideo::class);
        $this->addAction('getVideo', GetVideo::class);
        $this->addAction('listVideos', ListVideos::class);
        $this->addAction('updateVideo', UpdateVideo::class);
        $this->addAction('deleteVideo', DeleteVideo::class);

        // Timelines and thumbnails
        $this->addAction('getTimeline', GetTimelines::class);
        $this->addAction('getThumbnail', GetThumbnail::class);

        // Captions
        $this->addAction('createCaption', CreateCaption::class);
        $this->addAction('listCaptions', ListCaptions::class);
        $this->addAction('updateCaption', UpdateCaption::class);
        $this->addAction('deleteCaption', DeleteCaption::class);

        // Renditions
        $this->addAction('createRendition', CreateRendition::class);
        $this->addAction('getRendition', GetRendition::class);
        $this->addAction('listRenditions', ListRenditions::class);
        $this->addAction('deleteRendition', DeleteRendition::class);

        // Playback. HLS, DASH, and CMAF master manifests get separate routes so the
        // URL keeps its .m3u8/.mpd extension for players that infer the container
        // from it (ExoPlayer, AVURLAsset).
        $this->addAction('getHlsManifest', GetHlsManifest::class);
        $this->addAction('getDashManifest', GetDashManifest::class);
        $this->addAction('getCmafHlsManifest', GetCmafHlsManifest::class);
        $this->addAction('getCmafDashManifest', GetCmafDashManifest::class);
        $this->addAction('getStreamManifest', GetStreamManifest::class);
        $this->addAction('getCmafStreamManifest', GetCmafStreamManifest::class);
        $this->addAction('getSegment', GetSegment::class);
        $this->addAction('getCaptionManifest', GetCaptionManifest::class);
        $this->addAction('getCaptionSegment', GetCaptionSegment::class);

        // Licences for protected videos
        $this->addAction(CreateWidevineLicense::getName(), new CreateWidevineLicense());
        $this->addAction(CreatePlayReadyLicense::getName(), new CreatePlayReadyLicense());
        $this->addAction(CreateFairPlayLicense::getName(), new CreateFairPlayLicense());
        $this->addAction(GetFairPlayCertificate::getName(), new GetFairPlayCertificate());
        $this->addAction(CreateClearKeyLicense::getName(), new CreateClearKeyLicense());

        // Codecs
        $this->addAction('listCodecs', ListCodecs::class);
    }
}
