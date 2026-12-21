<?php

namespace Appwrite\Platform\Modules\Avatars\Http\QR;

use Appwrite\Platform\Modules\Avatars\Http\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\MethodType;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use chillerlan\QRCode\Data\MaskPatternTester;
use chillerlan\QRCode\QRCode;
use chillerlan\QRCode\QROptions;
use Utopia\Image\Blank;
use Utopia\Image\Canvas;
use Utopia\Image\Format;
use Utopia\Image\Path;
use Utopia\Image\Transform;
use Utopia\Platform\Action as UtopiaAction;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;
use Utopia\Validator\Range;
use Utopia\Validator\Text;

class Get extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'getQR';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(UtopiaAction::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/avatars/qr')
            ->desc('Get QR code')
            ->groups(['api', 'avatars'])
            ->label('scope', 'avatars.read')
            ->label('sdk', new Method(
                namespace: 'avatars',
                group: null,
                name: 'getQR',
                description: '/docs/references/avatars/get-qr.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                type: MethodType::LOCATION,
                locationAuth: ['Project', 'Environment', 'ImpersonateUserId'],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_NONE,
                    )
                ],
                contentType: ContentType::IMAGE_PNG
            ))
            ->param('text', '', new Text(512), 'Plain text to be converted to QR code image.')
            ->param('size', 400, new Range(1, 1000), 'QR code size. Pass an integer between 1 to 1000. Defaults to 400.', true)
            ->param('margin', 1, new Range(0, 10), 'Margin from edge. Pass an integer between 0 to 10. Defaults to 1.', true)
            ->param('download', false, new Boolean(true), 'Return resulting image with \'Content-Disposition: attachment \' headers for the browser to start downloading it. Pass 0 for no header, or 1 for otherwise. Default value is set to 0.', true)
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(string $text, int $size, int $margin, bool $download, Response $response)
    {
        $qr = new QRCode(new QROptions([
            'addQuietzone' => true,
            'quietzoneSize' => $margin,
        ]));
        if ($text === '0') {
            // php-qrcode 4.3 checks empty($text) before selecting the numeric encoder.
            $encoder = $qr->initDataInterface($text);
            $matrix = $encoder->initMatrix((new MaskPatternTester($encoder))->getBestMaskPattern());
            $matrix->setQuietZone($margin);
        } else {
            $matrix = $qr->getMatrix($text);
        }

        // One square of path for every dark module, drawn 15 pixels to a module
        $modules = '';
        foreach ($matrix->matrix(true) as $y => $row) {
            foreach ($row as $x => $dark) {
                $modules .= $dark ? "M{$x} {$y}h1v1h-1Z" : '';
            }
        }

        $scale = 15;
        $side = $matrix->size() * $scale;
        $image = (new Canvas(new Blank($side, $side, '#ffffff')))
            ->draw(new Path($modules, '#000000', scale: $scale))
            ->apply(new Transform(width: $size, height: $size));

        if ($download) {
            $response->addHeader('Content-Disposition', 'attachment; filename="qr.png"');
        }

        $response
            ->addHeader('Cache-Control', 'private, max-age=3888000') // 45 days
            ->setContentType('image/png')
            ->send($image->encode(Format::Png, 90));
    }
}
