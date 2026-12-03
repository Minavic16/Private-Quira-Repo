import 'dart:async';
import 'dart:convert';
import 'dart:io';

/// A stable failure crossing the API boundary.
///
/// The server returns RFC 9457 problem details with a machine-readable `code`.
/// Clients branch on [code] and [statusCode], never on human-facing prose.
class ApiException implements Exception {
  const ApiException({
    required this.statusCode,
    required this.code,
    required this.message,
    this.field,
    this.retryAfterSeconds,
  });

  final int statusCode;
  final String code;
  final String message;
  final String? field;
  final int? retryAfterSeconds;

  bool get isUnauthenticated => statusCode == 401;

  bool get isRetryable =>
      statusCode == 0 || statusCode == 429 || statusCode >= 500;

  @override
  String toString() => 'ApiException($statusCode, $code): $message';
}

class ApiObjectResponse {
  const ApiObjectResponse({required this.data, required this.rawBody});

  final Map<String, dynamic> data;
  final String rawBody;
}

class ApiTransportResponse {
  const ApiTransportResponse({
    required this.statusCode,
    required this.body,
    this.headers = const {},
  });

  final int statusCode;
  final String? body;
  final Map<String, String> headers;
}

/// An injectable HTTP transport. Production uses [IoApiTransport]; tests use a
/// deterministic fake without opening sockets.
abstract class ApiTransport {
  Future<ApiTransportResponse> send({
    required String method,
    required Uri uri,
    required Map<String, String> headers,
    String? body,
    required Duration timeout,
  });

  void close();
}

class IoApiTransport implements ApiTransport {
  IoApiTransport({HttpClient? client})
    : _client = client ?? HttpClient()
        ..connectionTimeout = const Duration(seconds: 10);

  final HttpClient _client;

  @override
  Future<ApiTransportResponse> send({
    required String method,
    required Uri uri,
    required Map<String, String> headers,
    String? body,
    required Duration timeout,
  }) async {
    try {
      final request = await _client.openUrl(method, uri).timeout(timeout);
      for (final entry in headers.entries) {
        request.headers.set(entry.key, entry.value);
      }
      if (body != null) {
        request.write(body);
      }
      final response = await request.close().timeout(timeout);
      final text = await response
          .transform(utf8.decoder)
          .join()
          .timeout(timeout);
      final responseHeaders = <String, String>{};
      response.headers.forEach((name, values) {
        if (values.isNotEmpty) responseHeaders[name] = values.join(', ');
      });
      return ApiTransportResponse(
        statusCode: response.statusCode,
        body: text.isEmpty ? null : text,
        headers: responseHeaders,
      );
    } on TimeoutException {
      throw const ApiException(
        statusCode: 0,
        code: 'timeout',
        message: 'The server did not respond in time.',
      );
    } on SocketException {
      throw const ApiException(
        statusCode: 0,
        code: 'network_unavailable',
        message: 'The server could not be reached.',
      );
    } on HttpException {
      throw const ApiException(
        statusCode: 0,
        code: 'network_unavailable',
        message: 'The server could not be reached.',
      );
    }
  }

  @override
  void close() => _client.close(force: true);
}

/// A small JSON client for the versioned Quira API.
///
/// Authentication is supplied by a callback so the client never owns or logs a
/// bearer token. Callers must keep tokens in platform secure storage.
class ApiClient {
  ApiClient({
    required this.baseUrl,
    required ApiTransport transport,
    this.tokenProvider,
    this.timeout = const Duration(seconds: 20),
  }) : _transport = transport;

  final Uri baseUrl;
  final ApiTransport _transport;
  final Future<String?> Function()? tokenProvider;
  final Duration timeout;

  Uri resolve(String path, [Map<String, String?>? query]) {
    final basePath = baseUrl.path.endsWith('/')
        ? baseUrl.path.substring(0, baseUrl.path.length - 1)
        : baseUrl.path;
    final suffix = path.startsWith('/') ? path : '/$path';
    final cleaned = <String, String>{};
    if (query != null) {
      for (final entry in query.entries) {
        final value = entry.value;
        if (value != null && value.isNotEmpty) {
          cleaned[entry.key] = value;
        }
      }
    }
    return baseUrl.replace(
      path: '$basePath$suffix',
      queryParameters: cleaned.isEmpty ? null : cleaned,
    );
  }

  Future<Map<String, dynamic>> getObject(
    String path, {
    Map<String, String?>? query,
  }) async {
    final response = await _send('GET', resolve(path, query));
    return _asObject(response);
  }

  /// Returns the decoded object together with the exact response body so a
  /// caller can cache server-owned JSON without inventing a second encoding.
  Future<ApiObjectResponse> getObjectWithBody(
    String path, {
    Map<String, String?>? query,
  }) async {
    final response = await _send('GET', resolve(path, query));
    return ApiObjectResponse(
      data: _asObject(response),
      rawBody: response.body ?? '',
    );
  }

  Future<Map<String, dynamic>> postObject(
    String path, {
    Object? body,
    Map<String, String?>? query,
  }) async {
    final response = await _send('POST', resolve(path, query), body: body);
    return _asObject(response);
  }

  Future<ApiObjectResponse> postObjectWithBody(
    String path, {
    Object? body,
    Map<String, String?>? query,
  }) async {
    final response = await _send('POST', resolve(path, query), body: body);
    return ApiObjectResponse(
      data: _asObject(response),
      rawBody: response.body ?? '',
    );
  }

  Future<Map<String, dynamic>?> postObjectOrNull(
    String path, {
    Object? body,
    Map<String, String?>? query,
  }) async {
    final response = await _send('POST', resolve(path, query), body: body);
    if (response.statusCode == HttpStatus.noContent) return null;
    return _asObject(response);
  }

  Future<void> delete(String path) async {
    await _send('DELETE', resolve(path));
  }

  Future<ApiTransportResponse> _send(
    String method,
    Uri uri, {
    Object? body,
  }) async {
    final headers = <String, String>{'Accept': 'application/json'};
    final token = await tokenProvider?.call();
    if (token != null && token.isNotEmpty) {
      headers['Authorization'] = 'Bearer $token';
    }
    final encoded = body == null ? null : jsonEncode(body);
    if (encoded != null) {
      headers['Content-Type'] = 'application/json';
    }

    ApiTransportResponse response;
    try {
      response = await _transport.send(
        method: method,
        uri: uri,
        headers: headers,
        body: encoded,
        timeout: timeout,
      );
    } on ApiException {
      rethrow;
    } catch (error) {
      throw ApiException(
        statusCode: 0,
        code: 'network_unavailable',
        message: 'The server could not be reached: $error',
      );
    }

    if (response.statusCode >= 200 && response.statusCode < 300) {
      return response;
    }
    throw _problem(response);
  }

  Map<String, dynamic> _asObject(ApiTransportResponse response) {
    final body = response.body;
    if (body == null || body.trim().isEmpty) {
      return const {};
    }
    final decoded = jsonDecode(body);
    if (decoded is Map<String, dynamic>) return decoded;
    throw const ApiException(
      statusCode: 0,
      code: 'invalid_response',
      message: 'The server returned an unexpected response shape.',
    );
  }

  ApiException _problem(ApiTransportResponse response) {
    String code = 'http_${response.statusCode}';
    String message = 'The request failed.';
    String? field;
    int? retryAfter;
    final body = response.body;
    if (body != null && body.trim().isNotEmpty) {
      try {
        final decoded = jsonDecode(body);
        if (decoded is Map<String, dynamic>) {
          code = decoded['code'] as String? ?? code;
          message = decoded['detail'] as String? ?? message;
          field = decoded['field'] as String?;
        }
      } on FormatException {
        // A non-JSON error body is never surfaced verbatim.
      }
    }
    final header = response.headers['retry-after'];
    if (header != null) {
      retryAfter = int.tryParse(header);
    }
    return ApiException(
      statusCode: response.statusCode,
      code: code,
      message: message,
      field: field,
      retryAfterSeconds: retryAfter,
    );
  }

  void close() => _transport.close();
}
