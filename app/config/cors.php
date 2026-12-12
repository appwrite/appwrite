<?php

/**
 * CORS Configuration
 *
 * Centralised list of allowed methods, headers, and exposed headers for CORS responses.
 */
return [
    'allowedMethods' => ['GET', 'POST', 'PUT', 'PATCH', 'DELETE'],
    'allowedHeaders' => [
        'Accept',
        'Origin',
        'Cookie',
        'Set-Cookie',
        // Content
        'Content-Type',
        'Content-Range',
        // Appwrite
        'X-Appwrite-Project',
        'X-Appwrite-Key',
        'X-Appwrite-Locale',
        'X-Appwrite-Mode',
        'X-Appwrite-JWT',
        'X-Appwrite-Organization',
        'X-Appwrite-Environment',
        'X-Appwrite-Response-Format',
        'X-Appwrite-Timeout',
        'X-Appwrite-ID',
        'X-Appwrite-Timestamp',
        'X-Appwrite-Session',
        'X-Appwrite-Platform',
        'X-Appwrite-Impersonate-User-Id',
        'X-Appwrite-Impersonate-User-Email',
        'X-Appwrite-Impersonate-User-Phone',
        'X-Appwrite-Reason',
        // SDK generator
        'X-SDK-Version',
        'X-SDK-Name',
        'X-SDK-Language',
        'X-SDK-Platform',
        'X-SDK-GraphQL',
        'X-SDK-Profile',
        // DRM: a PlayReady device posts its licence request with a SOAP action,
        // so a browser asks for it in the preflight of a video licence route.
        'SOAPAction',
        // Caching
        'Range',
        'Cache-Control',
        'Expires',
        'Pragma',
        // Server to server
        'X-Fallback-Cookies',
        'X-Requested-With',
        'X-Forwarded-For',
        'X-Forwarded-User-Agent',
        'X-Forwarded-IP',
    ],
    'exposedHeaders' => [
        'X-Appwrite-Session',
        'X-Fallback-Cookies',
    ],
];
