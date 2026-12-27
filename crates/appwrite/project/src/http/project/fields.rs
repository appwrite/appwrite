//! Validators and SDK defaults shared by the Project declarations.
use appwrite_core::platform::params::Parameter;
use serde_json::{Value, json};

pub(super) enum Field {
    Labels,
    Protocol,
    Enabled,
    Service,
    SmtpHost,
    SmtpPort,
    NullableText,
    SmtpPassword,
    NullableEmail,
    SmtpSecurity,
    NullableFlag,
    Recipients,
    LegacyText,
    LegacyEmail,
    LegacyHostname,
    LegacyPort,
    LegacyPassword,
    LegacySecurity,
    Template,
    Locale,
    VariableKey,
    VariableValue,
    Secret,
    Description,
    UpdatedVariableKey,
    Name,
    Scopes,
    Expiry,
    Duration,
    PlatformName,
    Hostname,
    LegacyPlatformKey,
    Identifier,
    Fingerprints,
    UpdatedFingerprints,
    Phone,
    Otp,
    NormalizedPhone,
    OptionalFlag,
    RelyingParty,
    DenyList,
    Disabled,
    Codec,
    MethodId,
    ProviderId,
    ClientSecret,
    GithubPrompt,
    DiscordPrompt,
    GooglePrompt,
    NativeClients,
    ZohoPrompt,
    SalesforcePrompt,
    Url,
    Auth0Prompt,
    TokenUrl,
    UserInfoUrl,
    OidcPrompt,
    MaxAge,
    Domain,
    OktaPrompt,
    PrivateKey,
    MicrosoftPrompt,
    KakaoPrompt,
    VideoProviderId,
    VideoProviderName,
    VideoProviderEnabled,
    Signer,
    UpdatedSigner,
    WidevineSecret,
    UpdatedWidevineSecret,
    WidevineIv,
    UpdatedWidevineIv,
    Endpoint,
    OptionalEndpoint,
    UpdatedEndpoint,
    LicenceDuration,
    UpdatedLicenceDuration,
    Certificate,
    UpdatedCertificate,
    KeyServerSecret,
    UpdatedKeyServerSecret,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::Labels => {
                json!({"validator":"Text","default":[],"example":"[\"production\"]","arrayMax":1000,"max":36,"alphabet":"alphanumeric"})
            }
            Self::Protocol => {
                json!({"validator":"Protocols","default":"","strict":true,"enum":{"name":"ProjectProtocolId"}})
            }
            Self::Enabled => json!({"validator":"Boolean","default":null,"loose":false}),
            Self::Service => {
                json!({"validator":"OptionalServices","default":"","strict":true,"enum":{"name":"ProjectServiceId"}})
            }
            Self::SmtpHost => json!({"validator":"Hostname","default":null,"optional":true,"nullable":true}),
            Self::SmtpPort => {
                json!({"validator":"Integer","default":null,"optional":true,"example":"587","nullable":true,"loose":false})
            }
            Self::NullableText => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":256,"min":0})
            }
            Self::SmtpPassword => {
                json!({"validator":"PasswordFormat","default":null,"optional":true,"nullable":true,"max":256,"min":0})
            }
            Self::NullableEmail => {
                json!({"validator":"Email","default":null,"optional":true,"nullable":true,"allowEmpty":true})
            }
            Self::SmtpSecurity => {
                json!({"validator":"WhiteList","default":null,"optional":true,"nullable":true,"values":["tls","ssl"],"strict":true,"enum":{"name":"ProjectSMTPSecure"}})
            }
            Self::NullableFlag => {
                json!({"validator":"Boolean","default":null,"optional":true,"nullable":true,"loose":false})
            }
            Self::Recipients => {
                json!({"validator":"Email","default":[],"example":"[\"recipient@example.com\"]","arrayMax":10})
            }
            Self::LegacyText => json!({"validator":"Text","default":"","optional":true,"deprecated":true,"max":256}),
            Self::LegacyEmail => json!({"validator":"Email","default":"","optional":true,"deprecated":true}),
            Self::LegacyHostname => json!({"validator":"Hostname","default":"","optional":true,"deprecated":true}),
            Self::LegacyPort => {
                json!({"validator":"Integer","default":null,"optional":true,"deprecated":true,"example":"587","loose":false})
            }
            Self::LegacyPassword => {
                json!({"validator":"PasswordFormat","default":"","optional":true,"deprecated":true,"max":256,"min":1})
            }
            Self::LegacySecurity => {
                json!({"validator":"WhiteList","default":"","optional":true,"deprecated":true,"values":["tls","ssl"],"strict":true})
            }
            Self::Template => {
                json!({"validator":"EmailTemplates","default":"","strict":true,"enum":{"name":"ProjectEmailTemplateId"}})
            }
            Self::Locale => {
                json!({"validator":"LocaleCodes","default":"","optional":true,"injections":["localeCodes"],"enum":{"name":"ProjectEmailTemplateLocale"}})
            }
            Self::VariableKey => json!({"validator":"VariableKey","default":null,"max":255}),
            Self::VariableValue => json!({"validator":"Text","default":null,"max":8192,"min":0}),
            Self::Secret => json!({"validator":"Boolean","default":true,"optional":true,"loose":false}),
            Self::Description => json!({"validator":"Text","default":"","optional":true,"max":1024,"min":0}),
            Self::UpdatedVariableKey => {
                json!({"validator":"VariableKey","default":null,"optional":true,"nullable":true,"max":255})
            }
            Self::Name => json!({"validator":"Text","default":null,"max":128}),
            Self::Scopes => {
                json!({"validator":"ProjectScopes","default":[],"example":"[\"users.read\"]","arrayMax":200,"strict":true,"enum":{"name":"ProjectKeyScopes"}})
            }
            Self::Expiry => json!({"validator":"Datetime","default":null,"optional":true,"nullable":true}),
            Self::Duration => json!({"validator":"Range","default":null,"example":"600","min":1,"max":3600}),
            Self::PlatformName => json!({"validator":"Text","default":null,"max":128,"requireNonBlank":true}),
            Self::Hostname => json!({"validator":"Hostname","default":"","optional":true,"example":"app.example.com"}),
            Self::LegacyPlatformKey => {
                json!({"validator":"Text","default":"","optional":true,"deprecated":true,"max":256,"requireNonBlank":true})
            }
            Self::Identifier => json!({"validator":"Text","default":"","max":256,"requireNonBlank":true}),
            Self::Fingerprints => json!({"validator":"Fingerprint","default":[],"optional":true,"arrayMax":100}),
            Self::UpdatedFingerprints => {
                json!({"validator":"Fingerprint","default":null,"optional":true,"nullable":true,"arrayMax":100})
            }
            Self::Phone => json!({"validator":"Phone","default":null}),
            Self::Otp => json!({"validator":"Text","default":"","max":6,"min":6,"alphabet":"digits"}),
            Self::NormalizedPhone => json!({"validator":"Phone","default":null,"normalize":true}),
            Self::OptionalFlag => json!({"validator":"Boolean","default":null,"optional":true,"loose":false}),
            Self::RelyingParty => json!({"validator":"Text","default":"","max":253,"min":0}),
            Self::DenyList => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"arrayMax":100,"max":256})
            }
            Self::Disabled => json!({"validator":"Boolean","default":false,"loose":false}),
            Self::Codec => {
                json!({"validator":"WhiteList","default":"h264","optional":true,"values":["h264","hevc","vp9"],"strict":true,"enum":{"name":"VideoCodecId"}})
            }
            Self::MethodId => {
                json!({"validator":"AuthMethods","default":"","strict":true,"enum":{"name":"ProjectAuthMethodId"}})
            }
            Self::ProviderId => {
                json!({"validator":"OAuthProviders","default":"","aliases":["provider"],"strict":true,"enum":{"name":"ProjectOAuthProviderId","exclude":["mock","mock-unverified","mock-no-email","mock-link-only","chatgpt"]}})
            }
            Self::ClientSecret => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":512,"min":0})
            }
            Self::GithubPrompt => {
                json!({"validator":"WhiteList","default":null,"optional":true,"nullable":true,"arrayMax":1,"values":["select_account"],"strict":true,"enum":{"name":"ProjectOAuth2GitHubPrompt"}})
            }
            Self::DiscordPrompt => {
                json!({"validator":"WhiteList","default":null,"optional":true,"nullable":true,"arrayMax":1,"values":["none","consent"],"strict":true,"enum":{"name":"ProjectOAuth2DiscordPrompt"}})
            }
            Self::GooglePrompt => {
                json!({"validator":"WhiteList","default":null,"optional":true,"nullable":true,"arrayMax":3,"values":["none","consent","select_account"],"strict":true,"enum":{"name":"ProjectOAuth2GooglePrompt"}})
            }
            Self::NativeClients => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"arrayMax":20,"max":256,"min":0})
            }
            Self::ZohoPrompt => {
                json!({"validator":"WhiteList","default":null,"optional":true,"nullable":true,"arrayMax":1,"values":["consent"],"strict":true,"enum":{"name":"ProjectOAuth2ZohoPrompt"}})
            }
            Self::SalesforcePrompt => {
                json!({"validator":"WhiteList","default":null,"optional":true,"nullable":true,"arrayMax":2,"values":["login","consent"],"strict":true,"enum":{"name":"ProjectOAuth2SalesforcePrompt"}})
            }
            Self::Url => json!({"validator":"URL","default":null,"optional":true,"nullable":true,"allowEmpty":true}),
            Self::Auth0Prompt => {
                json!({"validator":"WhiteList","default":null,"optional":true,"nullable":true,"arrayMax":3,"values":["none","login","consent"],"strict":true,"enum":{"name":"ProjectOAuth2Auth0Prompt"}})
            }
            Self::TokenUrl => {
                json!({"validator":"URL","default":null,"optional":true,"aliases":["tokenUrl"],"nullable":true,"allowEmpty":true})
            }
            Self::UserInfoUrl => {
                json!({"validator":"URL","default":null,"optional":true,"aliases":["userInfoUrl"],"nullable":true,"allowEmpty":true})
            }
            Self::OidcPrompt => {
                json!({"validator":"WhiteList","default":null,"optional":true,"nullable":true,"arrayMax":4,"values":["none","login","consent","select_account"],"strict":true,"enum":{"name":"ProjectOAuth2OidcPrompt"}})
            }
            Self::MaxAge => {
                json!({"validator":"Range","default":null,"optional":true,"nullable":true,"min":0,"max":i64::MAX})
            }
            Self::Domain => {
                json!({"validator":"Domain","default":null,"optional":true,"nullable":true,"allowEmpty":true})
            }
            Self::OktaPrompt => {
                json!({"validator":"WhiteList","default":null,"optional":true,"nullable":true,"arrayMax":3,"values":["none","login","consent"],"strict":true,"enum":{"name":"ProjectOAuth2OktaPrompt"}})
            }
            Self::PrivateKey => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":4096,"min":0})
            }
            Self::MicrosoftPrompt => {
                json!({"validator":"WhiteList","default":null,"optional":true,"nullable":true,"arrayMax":1,"values":["none","login","consent","select_account"],"strict":true,"enum":{"name":"ProjectOAuth2MicrosoftPrompt"}})
            }
            Self::KakaoPrompt => {
                json!({"validator":"WhiteList","default":null,"optional":true,"nullable":true,"arrayMax":4,"values":["none","login","create","select_account"],"strict":true,"enum":{"name":"ProjectOAuth2KakaoPrompt"}})
            }
            Self::VideoProviderId => json!({"validator":"CustomId","default":""}),
            Self::VideoProviderName => json!({"validator":"Text","default":"","max":128}),
            Self::VideoProviderEnabled => json!({"validator":"Boolean","default":true,"optional":true,"loose":false}),
            Self::Signer => json!({"validator":"Text","default":"","max":128}),
            Self::UpdatedSigner => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":128,"min":0})
            }
            Self::WidevineSecret => json!({"validator":"Text","default":"","max":64,"min":64}),
            Self::UpdatedWidevineSecret => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":64,"min":0})
            }
            Self::WidevineIv => json!({"validator":"Text","default":"","max":32,"min":32}),
            Self::UpdatedWidevineIv => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":32,"min":0})
            }
            Self::Endpoint => json!({"validator":"Text","default":"","max":2048}),
            Self::OptionalEndpoint => json!({"validator":"Text","default":"","optional":true,"max":2048,"min":0}),
            Self::UpdatedEndpoint => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":2048,"min":0})
            }
            Self::LicenceDuration => json!({"validator":"Range","default":0,"optional":true,"min":0,"max":31536000}),
            Self::UpdatedLicenceDuration => {
                json!({"validator":"Range","default":null,"optional":true,"nullable":true,"min":0,"max":31536000})
            }
            Self::Certificate => json!({"validator":"Text","default":"","max":8192}),
            Self::UpdatedCertificate => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":8192,"min":0})
            }
            Self::KeyServerSecret => json!({"validator":"Text","default":"","max":256,"min":32}),
            Self::UpdatedKeyServerSecret => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":256,"min":0})
            }
        }
    }
}
