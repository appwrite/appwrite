(() => {
    const isValidEmail = (email) => {
        if (!email) return false;
        const re = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
        return re.test(email);
    };

    const isValidPort = (value) => {
        const numeric = Number(value);
        if (!Number.isInteger(numeric)) return false;
        return numeric >= 1 && numeric <= 65535;
    };

    const isValidPassword = (value) => {
        if (!value) return false;
        return value.length >= 8 && /\S/.test(value);
    };

    // Mirrors Appwrite\Platform\Installer\Validator\ServicePassword.
    const SERVICE_PASSWORD_CHARACTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.~';
    const isValidServicePassword = (value) => {
        if (!value) return true;
        if (value.length < 16 || value.length > 128 || value.startsWith('-')) return false;
        return [...value].every((character) => SERVICE_PASSWORD_CHARACTERS.includes(character));
    };

    const isValidIPv4 = (host) => {
        if (!/^\d{1,3}(\.\d{1,3}){3}$/.test(host)) return false;
        return host.split('.').every((part) => {
            const num = Number(part);
            return num >= 0 && num <= 255;
        });
    };

    // URL rejects a malformed address in brackets, but canonicalizes a valid one
    // (2001:0db8::0:1 becomes 2001:db8::1), so only whether it parses is compared.
    const isValidIPv6 = (host) => {
        if (!host.includes(':')) return false;
        if (![...host].every((character) => '0123456789abcdefABCDEF:.'.includes(character))) return false;
        try {
            new URL(`http://[${host}]`);
            return true;
        } catch (error) {
            return false;
        }
    };

    const isValidHostnameLabel = (label) => {
        if (!label || label.length > 63) return false;
        if (label.startsWith('-') || label.endsWith('-')) return false;
        return /^[a-zA-Z0-9-]+$/.test(label);
    };

    const isValidDomain = (host) => {
        if (host.length > 253) return false;
        const labels = host.split('.');
        return labels.every((label) => isValidHostnameLabel(label));
    };

    const isValidHost = (host) => {
        if (host === 'localhost') return true;
        if (isValidIPv4(host)) return true;
        if (isValidIPv6(host)) return true;
        return isValidDomain(host);
    };

    const isValidHostnameInput = (value) => {
        if (!value) return false;
        const trimmed = value.trim();
        if (!trimmed) return false;

        let host = trimmed;
        let port = null;

        if (trimmed.startsWith('[')) {
            const match = trimmed.match(/^\[([^\]]+)\](?::(\d+))?$/);
            if (!match) return false;
            host = match[1] || '';
            port = match[2] || null;
        } else {
            const parts = trimmed.split(':');
            if (parts.length > 2) return false;
            if (parts.length === 2) {
                // Trailing colon with no digits is an explicit but empty port.
                if (!parts[1]) return false;
                host = parts[0];
                port = parts[1];
            }
        }

        if (port !== null && !isValidPort(port)) {
            return false;
        }

        return isValidHost(host);
    };

    const extractHostname = (value) => {
        if (!value) return '';
        const trimmed = value.trim();
        if (trimmed.startsWith('[')) {
            const end = trimmed.indexOf(']');
            if (end !== -1) {
                return trimmed.slice(1, end);
            }
            return trimmed;
        }
        const colonCount = (trimmed.match(/:/g) || []).length;
        if (colonCount === 1) {
            return trimmed.split(':')[0];
        }
        return trimmed;
    };

    // A published port as Docker takes it: 8080, or bound to one host interface
    // (127.0.0.1:8080, [::1]:8080).
    const isValidPublishedPort = (value) => {
        const trimmed = (value || '').trim();
        const separator = trimmed.lastIndexOf(':');
        const port = trimmed.slice(separator + 1);
        if (String(Number(port)) !== port || !isValidPort(port)) return false;
        if (separator === -1) return true;

        const host = trimmed.slice(0, separator);
        if (host.startsWith('[') && host.endsWith(']')) {
            return isValidIPv6(host.slice(1, -1));
        }
        return isValidIPv4(host);
    };

    const extractPort = (value) => {
        const trimmed = (value || '').trim();
        return trimmed.slice(trimmed.lastIndexOf(':') + 1);
    };

    const LOCAL_HOSTS = new Set(['localhost', '127.0.0.1', '::1', '0.0.0.0']);

    const isLocalHost = (host) => {
        if (!host) return false;
        const normalized = host.toLowerCase();
        return LOCAL_HOSTS.has(normalized);
    };

    const isIPAddress = (host) => {
        if (!host) return false;
        return isValidIPv4(host) || isValidIPv6(host);
    };

    window.InstallerStepsValidation = {
        isValidEmail,
        isValidPort,
        isValidPublishedPort,
        extractPort,
        isValidPassword,
        isValidServicePassword,
        isValidHostnameInput,
        extractHostname,
        isLocalHost,
        isIPAddress
    };
})();
