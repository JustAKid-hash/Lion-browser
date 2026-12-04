use std::{fmt, str::FromStr};

use crate::error::{Error, Result};

/// LION status codes.
///
/// The 1xx–5xx range keeps HTTP's meaning on purpose: a browser developer
/// already knows `404`, and there is no value in inventing a parallel
/// vocabulary for the same situations. Lion adds a 6xx range for failures that
/// only exist on this network.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum Status {
    // 1xx — negotiation
    Continue = 100,
    SwitchingProtocols = 101,

    // 2xx — success
    Ok = 200,
    Created = 201,
    Accepted = 202,
    NoContent = 204,
    PartialContent = 206,

    // 3xx — redirection
    MovedPermanently = 301,
    Found = 302,
    NotModified = 304,
    TemporaryRedirect = 307,
    PermanentRedirect = 308,

    // 4xx — the request is wrong
    BadRequest = 400,
    Unauthorized = 401,
    Forbidden = 403,
    NotFound = 404,
    MethodNotAllowed = 405,
    NotAcceptable = 406,
    RequestTimeout = 408,
    Conflict = 409,
    Gone = 410,
    PayloadTooLarge = 413,
    UnsupportedMediaType = 415,
    ImATeapot = 418,
    UnprocessableEntity = 422,
    TooManyRequests = 429,

    // 5xx — the server is wrong
    InternalServerError = 500,
    NotImplemented = 501,
    BadGateway = 502,
    ServiceUnavailable = 503,
    GatewayTimeout = 504,

    // 6xx — Lion-network specific
    ProtocolVersionMismatch = 601,
    UntrustedCertificate = 602,
    LuaRuntimeError = 603,
    NodeHandlerError = 604,
    DomainNotRegistered = 605,
    InvalidDnsSignature = 606,
    RegistryRateLimited = 607,
    RegistryChallengePending = 608,
}

impl Status {
    pub fn code(self) -> u16 {
        self as u16
    }

    /// The reason phrase sent on the wire.
    pub fn reason(self) -> &'static str {
        use Status::*;
        match self {
            Continue => "Continue",
            SwitchingProtocols => "Switching Protocols",
            Ok => "OK",
            Created => "Created",
            Accepted => "Accepted",
            NoContent => "No Content",
            PartialContent => "Partial Content",
            MovedPermanently => "Moved Permanently",
            Found => "Found",
            NotModified => "Not Modified",
            TemporaryRedirect => "Temporary Redirect",
            PermanentRedirect => "Permanent Redirect",
            BadRequest => "Bad Request",
            Unauthorized => "Unauthorized",
            Forbidden => "Forbidden",
            NotFound => "Not Found",
            MethodNotAllowed => "Method Not Allowed",
            NotAcceptable => "Not Acceptable",
            RequestTimeout => "Request Timeout",
            Conflict => "Conflict",
            Gone => "Gone",
            PayloadTooLarge => "Payload Too Large",
            UnsupportedMediaType => "Unsupported Media Type",
            ImATeapot => "I'm a Teapot",
            UnprocessableEntity => "Unprocessable Entity",
            TooManyRequests => "Too Many Requests",
            InternalServerError => "Internal Server Error",
            NotImplemented => "Not Implemented",
            BadGateway => "Bad Gateway",
            ServiceUnavailable => "Service Unavailable",
            GatewayTimeout => "Gateway Timeout",
            ProtocolVersionMismatch => "Protocol Version Mismatch",
            UntrustedCertificate => "Untrusted Certificate",
            LuaRuntimeError => "Lua Runtime Error",
            NodeHandlerError => "Node Handler Error",
            DomainNotRegistered => "Domain Not Registered",
            InvalidDnsSignature => "Invalid DNS Signature",
            RegistryRateLimited => "Registry Rate Limited",
            RegistryChallengePending => "Registry Challenge Pending",
        }
    }

    pub fn is_informational(self) -> bool {
        (100..200).contains(&self.code())
    }

    pub fn is_success(self) -> bool {
        (200..300).contains(&self.code())
    }

    pub fn is_redirect(self) -> bool {
        (300..400).contains(&self.code())
    }

    pub fn is_client_error(self) -> bool {
        (400..500).contains(&self.code())
    }

    pub fn is_server_error(self) -> bool {
        (500..600).contains(&self.code())
    }

    pub fn is_lion_error(self) -> bool {
        (600..700).contains(&self.code())
    }

    pub fn parse(text: &str) -> Result<Self> {
        let code = text
            .split_whitespace()
            .next()
            .ok_or_else(|| Error::malformed("empty status line"))?
            .parse::<u16>()
            .map_err(|_| Error::malformed(format!("bad status code in `{text}`")))?;
        Self::from_code(code).ok_or_else(|| Error::malformed(format!("unknown status code {code}")))
    }
}

impl From<Status> for u16 {
    fn from(status: Status) -> Self {
        status.code()
    }
}

impl Status {
    pub fn from_code(code: u16) -> Option<Self> {
        use Status::*;
        Some(match code {
            100 => Continue,
            101 => SwitchingProtocols,
            200 => Ok,
            201 => Created,
            202 => Accepted,
            204 => NoContent,
            206 => PartialContent,
            301 => MovedPermanently,
            302 => Found,
            304 => NotModified,
            307 => TemporaryRedirect,
            308 => PermanentRedirect,
            400 => BadRequest,
            401 => Unauthorized,
            403 => Forbidden,
            404 => NotFound,
            405 => MethodNotAllowed,
            406 => NotAcceptable,
            408 => RequestTimeout,
            409 => Conflict,
            410 => Gone,
            413 => PayloadTooLarge,
            415 => UnsupportedMediaType,
            418 => ImATeapot,
            422 => UnprocessableEntity,
            429 => TooManyRequests,
            500 => InternalServerError,
            501 => NotImplemented,
            502 => BadGateway,
            503 => ServiceUnavailable,
            504 => GatewayTimeout,
            601 => ProtocolVersionMismatch,
            602 => UntrustedCertificate,
            603 => LuaRuntimeError,
            604 => NodeHandlerError,
            605 => DomainNotRegistered,
            606 => InvalidDnsSignature,
            607 => RegistryRateLimited,
            608 => RegistryChallengePending,
            _ => return None,
        })
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.code(), self.reason())
    }
}

impl FromStr for Status {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        Self::parse(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_http() {
        assert_eq!(Status::Ok.to_string(), "200 OK");
        assert_eq!(Status::NotFound.to_string(), "404 Not Found");
        assert_eq!(
            Status::ProtocolVersionMismatch.to_string(),
            "601 Protocol Version Mismatch"
        );
    }

    #[test]
    fn parses_code_first_and_ignores_reason() {
        assert_eq!(Status::parse("404 Not Found").unwrap(), Status::NotFound);
        assert_eq!(Status::parse("204").unwrap(), Status::NoContent);
        assert_eq!(
            Status::parse("608 whatever the server wrote").unwrap(),
            Status::RegistryChallengePending
        );
    }

    #[test]
    fn classes_are_right() {
        assert!(Status::SwitchingProtocols.is_informational());
        assert!(Status::Created.is_success());
        assert!(Status::PermanentRedirect.is_redirect());
        assert!(Status::TooManyRequests.is_client_error());
        assert!(Status::GatewayTimeout.is_server_error());
        assert!(Status::InvalidDnsSignature.is_lion_error());
        assert!(!Status::Ok.is_lion_error());
    }

    #[test]
    fn rejects_unknown_codes() {
        assert!(Status::parse("299 Nope").is_err());
        assert_eq!(Status::from_code(699), None);
    }
}
