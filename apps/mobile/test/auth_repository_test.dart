import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/core/auth/auth_repository.dart';
import 'package:quira_mobile/core/auth/auth_session.dart';
import 'package:quira_mobile/core/auth/auth_store.dart';
import 'package:quira_mobile/core/network/api_client.dart';

import 'support/fake_api.dart';

void main() {
  final baseUrl = Uri.parse('https://api.example.com/api/v1');

  AuthSession session({
    String token = 'token-one',
    String learnerId = 'learner-one',
    bool guest = true,
    String expiresAt = '2099-01-01T00:00:00Z',
  }) {
    return AuthSession(
      learnerId: learnerId,
      sessionId: 'session-one',
      token: token,
      guest: guest,
      roles: const ['learner'],
      expiresAt: expiresAt,
    );
  }

  test('creates a guest and stores the opaque token securely', () async {
    final transport = FakeApiTransport((request) async {
      expect(request.method, 'POST');
      expect(request.uri.path, '/api/v1/auth/guest');
      return jsonResponse(201, {
        'learner_id': 'learner-one',
        'session_id': 'session-one',
        'token': 'opaque-token-value',
        'expires_at': '2099-01-01T00:00:00Z',
        'guest': true,
      });
    });
    final store = MemoryAuthSessionStore();
    final auth = AuthRepository(
      client: ApiClient(baseUrl: baseUrl, transport: transport),
      store: store,
    );

    final created = await auth.restore(displayName: 'Ada');

    expect(created, isNotNull);
    expect(created!.guest, isTrue);
    expect(created.learnerId, 'learner-one');
    expect((await store.read())?.token, 'opaque-token-value');
  });

  test('restores and refreshes an existing session online', () async {
    final store = MemoryAuthSessionStore(session());
    final transport = FakeApiTransport((request) async {
      expect(request.uri.path, '/api/v1/auth/session');
      expect(request.headers['Authorization'], 'Bearer token-one');
      return jsonResponse(200, {
        'learner_id': 'learner-one',
        'session_id': 'session-one',
        'email': null,
        'guest': false,
        'roles': ['learner', 'reviewer'],
        'expires_at': '2099-02-01T00:00:00Z',
      });
    });
    final auth = AuthRepository(
      client: ApiClient(
        baseUrl: baseUrl,
        transport: transport,
        tokenProvider: () async => (await store.read())?.token,
      ),
      store: store,
    );

    final restored = await auth.restore();

    expect(restored!.guest, isFalse);
    expect(restored.roles, contains('reviewer'));
    expect((await store.read())?.token, 'token-one');
  });

  test(
    'an invalid stored session is cleared before a new guest is made',
    () async {
      final store = MemoryAuthSessionStore(session());
      var sessionChecks = 0;
      final transport = FakeApiTransport((request) async {
        if (request.uri.path.endsWith('/auth/session')) {
          sessionChecks += 1;
          return jsonResponse(401, {
            'code': 'unauthenticated',
            'detail': 'A valid session is required.',
          });
        }
        return jsonResponse(201, {
          'learner_id': 'learner-two',
          'session_id': 'session-two',
          'token': 'token-two',
          'expires_at': '2099-01-01T00:00:00Z',
          'guest': true,
        });
      });
      final auth = AuthRepository(
        client: ApiClient(
          baseUrl: baseUrl,
          transport: transport,
          tokenProvider: () async => (await store.read())?.token,
        ),
        store: store,
      );

      final restored = await auth.restore();

      expect(sessionChecks, 1);
      expect(restored!.learnerId, 'learner-two');
      expect(restored.token, 'token-two');
    },
  );

  test('an unexpired cached session stays usable offline', () async {
    final store = MemoryAuthSessionStore(session());
    final transport = FakeApiTransport((request) async {
      throw const ApiException(
        statusCode: 0,
        code: 'network_unavailable',
        message: 'offline',
      );
    });
    final auth = AuthRepository(
      client: ApiClient(baseUrl: baseUrl, transport: transport),
      store: store,
    );

    final restored = await auth.restore();

    expect(restored, isNotNull);
    expect(restored!.token, 'token-one');
  });

  test(
    'guest conversion preserves the learner id and marks the session',
    () async {
      final store = MemoryAuthSessionStore(session());
      final transport = FakeApiTransport((request) async {
        expect(request.method, 'POST');
        expect(request.uri.path, '/api/v1/auth/guest/convert');
        return jsonResponse(200, {
          'learner_id': 'learner-one',
          'account_id': 'account-one',
          'email': 'ada@example.com',
          'guest': false,
        });
      });
      final auth = AuthRepository(
        client: ApiClient(
          baseUrl: baseUrl,
          transport: transport,
          tokenProvider: () async => (await store.read())?.token,
        ),
        store: store,
      );

      final converted = await auth.convertGuest(
        email: 'ada@example.com',
        password: 'correct horse battery',
        idempotencyKey: 'conversion-one',
      );

      expect(converted.learnerId, 'learner-one');
      expect(converted.guest, isFalse);
      expect(converted.email, 'ada@example.com');
      expect((await store.read())?.token, 'token-one');
    },
  );
}
