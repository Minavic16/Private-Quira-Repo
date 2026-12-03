import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/core/network/api_client.dart';

import 'support/fake_api.dart';

void main() {
  final baseUrl = Uri.parse('https://api.example.com/api/v1');

  test('resolves versioned paths and sends the bearer token', () async {
    final transport = FakeApiTransport((request) async {
      expect(request.method, 'GET');
      expect(
        request.uri.toString(),
        'https://api.example.com/api/v1/learning/progress',
      );
      expect(request.headers['Authorization'], 'Bearer token-value');
      return jsonResponse(200, {'objectives': <String>[], 'note': 'none'});
    });
    final client = ApiClient(
      baseUrl: baseUrl,
      transport: transport,
      tokenProvider: () async => 'token-value',
    );

    final result = await client.getObject('/learning/progress');

    expect(result['note'], 'none');
    expect(transport.requests, hasLength(1));
  });

  test('does not attach a token to an unauthenticated request', () async {
    final transport = FakeApiTransport((request) async {
      expect(request.headers.containsKey('Authorization'), isFalse);
      return jsonResponse(200, {'status': 'ok'});
    });
    final client = ApiClient(
      baseUrl: baseUrl,
      transport: transport,
      tokenProvider: () async => null,
    );

    await client.getObject('/meta');

    expect(transport.requests, hasLength(1));
  });

  test('maps problem details to a stable ApiException', () async {
    final transport = FakeApiTransport((request) async {
      return ApiTransportResponse(
        statusCode: 422,
        body:
            '{"type":"about:blank","title":"Validation failed","status":422,'
            '"detail":"expected a UUID","code":"validation_failed",'
            '"field":"package_id"}',
      );
    });
    final client = ApiClient(baseUrl: baseUrl, transport: transport);

    await expectLater(
      client.postObject('/learning/sessions', body: const {}),
      throwsA(
        isA<ApiException>()
            .having((error) => error.statusCode, 'status', 422)
            .having((error) => error.code, 'code', 'validation_failed')
            .having((error) => error.field, 'field', 'package_id')
            .having((error) => error.message, 'message', 'expected a UUID'),
      ),
    );
  });

  test('treats server and transport failures as retryable', () async {
    final serverError = FakeApiTransport(
      (request) async => ApiTransportResponse(statusCode: 503, body: null),
    );
    final client = ApiClient(baseUrl: baseUrl, transport: serverError);
    await expectLater(
      client.getObject('/meta'),
      throwsA(
        isA<ApiException>().having(
          (error) => error.isRetryable,
          'retryable',
          isTrue,
        ),
      ),
    );

    final offline = FakeApiTransport((request) async {
      throw const ApiException(
        statusCode: 0,
        code: 'network_unavailable',
        message: 'offline',
      );
    });
    final offlineClient = ApiClient(baseUrl: baseUrl, transport: offline);
    await expectLater(
      offlineClient.getObject('/meta'),
      throwsA(
        isA<ApiException>().having((error) => error.statusCode, 'status', 0),
      ),
    );
  });
}
