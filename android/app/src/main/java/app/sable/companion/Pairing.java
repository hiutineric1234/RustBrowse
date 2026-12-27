package app.sable.companion;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.cert.CertificateException;
import java.security.cert.X509Certificate;
import java.util.List;
import javax.net.ssl.*;

/** Trust is limited to the one certificate and IPv4 address shown on the user's PC. */
final class Pairing {
  final String ip;
  final InetAddress host;
  final int port;
  private final byte[] fingerprint, secret;
  Pairing(String code) throws Exception {
    if (code == null || code.length() > 200)
      throw new IOException("Invalid code");
    String[] fields = code.trim().split("\\|", -1);
    if (fields.length != 5 || !fields[0].equals("SABLE1"))
      throw new IOException("Not a Sable code");
    ip = fields[1];
    if (!ip.matches("[0-9]{1,3}(\\.[0-9]{1,3}){3}"))
      throw new IOException("Expected LAN IP");
    String[] octets = ip.split("\\.");
    byte[] bytes = new byte[4];
    for (int i = 0; i < 4; i++) {
      int num = Integer.parseInt(octets[i]);
      if (num > 255 || !Integer.toString(num).equals(octets[i]))
        throw new IOException("Invalid IP");
      bytes[i] = (byte) num;
    }
    host = InetAddress.getByAddress(bytes);
    if (!host.isSiteLocalAddress())
      throw new IOException("Expected a private network");
    port = Integer.parseInt(fields[2]);
    if (port < 1024 || port > 65535)
      throw new IOException("Invalid port");
    fingerprint = decode(fields[3]);
    secret = decode(fields[4]);
  }
  private static byte[] decode(String s) throws IOException {
    if (!s.matches("[0-9a-f]{64}"))
      throw new IOException("Invalid code");
    byte[] out = new byte[32];
    for (int i = 0; i < 32; i++)
      out[i] = (byte) Integer.parseInt(s.substring(i * 2, i * 2 + 2), 16);
    return out;
  }
  private class SessionTrust implements X509TrustManager {
    @Override
    public void checkClientTrusted(X509Certificate[] c, String type) throws CertificateException {
      throw new CertificateException("Server only");
    }
    @Override
    public X509Certificate[] getAcceptedIssuers() {
      return new X509Certificate[0];
    }
    @Override
    public void checkServerTrusted(X509Certificate[] chain, String type)
        throws CertificateException {
      try {
        if (chain == null || chain.length != 1)
          throw new CertificateException("Unexpected chain");
        X509Certificate leaf = chain[0];
        leaf.checkValidity();
        byte[] hash = MessageDigest.getInstance("SHA-256").digest(leaf.getEncoded());
        if (!MessageDigest.isEqual(fingerprint, hash))
          throw new CertificateException("Computer did not match");
        leaf.verify(leaf.getPublicKey());
        for (List<?> san : leaf.getSubjectAlternativeNames()) {
          if (Integer.valueOf(7).equals(san.get(0)) && ip.equals(san.get(1)))
            return;
        }
        throw new CertificateException("IP did not match");
      } catch (Exception e) {
        throw new CertificateException("Session validation failed", e);
      }
    }
  }
  int sync(Library library) throws Exception {
    SSLContext ctx = SSLContext.getInstance("TLS");
    ctx.init(null, new TrustManager[] {new SessionTrust()}, null);
    try (Socket raw = new Socket()) {
      raw.connect(new InetSocketAddress(host, port), 4500);
      raw.setSoTimeout(8000);
      try (SSLSocket tls = (SSLSocket) ctx.getSocketFactory().createSocket(raw, ip, port, true)) {
        tls.setSoTimeout(8000);
        tls.startHandshake();
        byte[] local = library.json().getBytes(StandardCharsets.UTF_8);
        if (local.length > Library.LIMIT)
          throw new IOException("Library too large");
        DataOutputStream out = new DataOutputStream(tls.getOutputStream());
        DataInputStream in = new DataInputStream(tls.getInputStream());
        out.write(secret);
        out.writeInt(local.length);
        out.write(local);
        out.flush();
        int n = in.readInt();
        if (n < 1 || n > Library.LIMIT)
          throw new IOException("Invalid size");
        byte[] body = new byte[n];
        in.readFully(body);
        int count = library.merge(new String(body, StandardCharsets.UTF_8));
        out.writeByte(1);
        out.flush();
        return count;
      }
    }
  }
}
