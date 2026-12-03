import 'dart:convert';

import 'package:quira_mobile/core/network/api_client.dart';

class RecordedRequest {
  const RecordedRequest({
    required this.method,
    required this.uri,
    required this.headers,
    this.body,
  });

  final String method;
  final Uri uri;
  final Map<String, String> headers;
  final String? body;

  Map<String, dynamic> get jsonBody {
    final value = body;
    if (value == null) return const {};
    final decoded = jsonDecode(value);
    return decoded is Map<String, dynamic> ? decoded : const {};
  }
}

class FakeApiTransport implements ApiTransport {
  FakeApiTransport(this.onSend);

  final Future<ApiTransportResponse> Function(RecordedRequest request) onSend;
  final List<RecordedRequest> requests = [];

  @override
  Future<ApiTransportResponse> send({
    required String method,
    required Uri uri,
    required Map<String, String> headers,
    String? body,
    required Duration timeout,
  }) {
    final request = RecordedRequest(
      method: method,
      uri: uri,
      headers: Map.unmodifiable(headers),
      body: body,
    );
    requests.add(request);
    return onSend(request);
  }

  @override
  void close() {}
}

ApiTransportResponse jsonResponse(int status, Object body) {
  return ApiTransportResponse(
    statusCode: status,
    body: body is String ? body : jsonEncode(body),
  );
}
