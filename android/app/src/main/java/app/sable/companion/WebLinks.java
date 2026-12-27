package app.sable.companion;

import android.icu.text.IDNA;
import android.net.Uri;
import java.net.URI;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;

/** Keep the live navigation budget independent of the persisted link format. */
final class WebLinks {
  private WebLinks() {}
  static final int LIVE = 65536;
  static final int STORED = 4096;
  private static final IDNA DOMAINS = IDNA.getUTS46Instance(
      IDNA.NONTRANSITIONAL_TO_ASCII | IDNA.USE_STD3_RULES | IDNA.CHECK_BIDI | IDNA.CHECK_CONTEXTJ);

  static boolean valid(String s, int maxBytes) {
    if (s == null || s.length() > maxBytes || s.contains("\\") || !Library.clean(s).equals(s))
      return false;
    try {
      URI u = new URI(s);
      return Library.utf8(s) <= maxBytes
          && ("http".equalsIgnoreCase(u.getScheme()) || "https".equalsIgnoreCase(u.getScheme()))
          && u.getHost() != null && u.getRawUserInfo() == null && u.getPort() <= 65535;
    } catch (Exception ignored) {
      return false;
    }
  }

  static boolean navigable(String s) {
    return valid(s, LIVE);
  }

  static String normalize(String raw, int maxBytes) throws Exception {
    String s = raw.trim();
    if (!s.contains("://"))
      s = "https://" + s;
    if (s.length() > maxBytes || !Library.clean(s).equals(s))
      throw new IllegalArgumentException("Unsupported address");
    URI u = new URI(s);
    String authority = u.getRawAuthority();
    if (authority == null || authority.contains("@"))
      throw new IllegalArgumentException("Invalid host");
    // java.net.URI does not recognise a Unicode host. Convert only the
    // domain, leaving the encoded path, query, fragment and port intact.
    if (u.getHost() == null) {
      int sep = authority.lastIndexOf(':');
      String host = sep < 0 ? authority : authority.substring(0, sep);
      String port = sep < 0 ? "" : authority.substring(sep);
      IDNA.Info info = new IDNA.Info();
      String ascii = DOMAINS.nameToASCII(host, new StringBuilder(), info).toString();
      if (info.hasErrors() || (!port.isEmpty() && !port.matches(":[0-9]{1,5}")))
        throw new IllegalArgumentException("Invalid domain");
      int first = s.indexOf("://") + 3;
      s = s.substring(0, first) + ascii + port + s.substring(first + authority.length());
      u = new URI(s);
    }
    if (!valid(s, maxBytes))
      throw new IllegalArgumentException("Use a web address without a password");
    String scheme = u.getScheme().toLowerCase(Locale.ROOT);
    int p = u.getPort();
    boolean omit =
        p == -1 || ("http".equals(scheme) && p == 80) || ("https".equals(scheme) && p == 443);
    String result = new URI(scheme + "://" + u.getHost().toLowerCase(Locale.ROOT)
        + (omit ? "" : ":" + p)
        + (u.getRawPath().isEmpty() ? "/" : u.getRawPath())
        + (u.getRawQuery() == null ? "" : "?" + u.getRawQuery())
        + (u.getRawFragment() == null ? "" : "#" + u.getRawFragment())).toASCIIString();
    if (!valid(result, maxBytes))
      throw new IllegalArgumentException("Address too long");
    return result;
  }

  private static final Set<String> TOKENS = new HashSet<>(Arrays.asList(
      "access_token", "id_token", "refresh_token", "token", "auth_token", "code", "otp",
      "sessionid", "session_id", "authorization", "password", "passwd", "passcode",
      "client_secret", "api_key", "apikey", "x-amz-signature", "x-goog-signature", "signature", "jwt"));
  private static boolean sensitiveKeys(String params) {
    if (params == null)
      return false;
    for (String pair : params.split("&")) {
      int eq = pair.indexOf('=');
      String key = Uri.decode(eq < 0 ? pair : pair.substring(0, eq));
      if (TOKENS.contains(key.toLowerCase(Locale.ROOT)))
        return true;
    }
    return false;
  }

  // This filters common temporary sign-in and password-reset links. It cannot
  // determine whether an arbitrary web page contains private information.
  static boolean sensitive(String address) {
    Uri uri = Uri.parse(address);
    String hash = uri.getEncodedFragment();
    if (hash != null && hash.contains("?"))
      hash = hash.substring(hash.indexOf('?') + 1);
    if (sensitiveKeys(uri.getEncodedQuery()) || sensitiveKeys(hash))
      return true;
    String path = uri.getPath();
    if (path == null)
      return false;
    path = path.toLowerCase(Locale.ROOT).replace('_', '-');
    for (String part : path.split("/"))
      if (part.equals("reset-password") || part.equals("password-reset") || part.equals("resetpassword")
          || part.equals("passwordreset") || part.equals("magic-link") || part.equals("magiclink"))
        return true;
    return path.contains("/auth/callback") || path.contains("/oauth/callback")
        || path.contains("/oauth2/callback");
  }
}
