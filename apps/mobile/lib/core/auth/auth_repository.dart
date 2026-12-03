import '../network/api_client.dart';
import 'auth_session.dart';
import 'auth_store.dart';

/// Guest-first authentication against the Quira API.
///
/// The canonical learner id is server-owned. If guest creation fails because
/// the server is unreachable, the caller receives the failure and must present
/// an honest local-only state instead of inventing a learner id.
class AuthRepository {
  AuthRepository({required ApiClient client, required AuthSessionStore store})
    : _client = client,
      _store = store;

  final ApiClient _client;
  final AuthSessionStore _store;

  Future<AuthSession?> current() => _store.read();

  /// Restores the stored session, verifies it online when possible and creates
  /// a guest when no session exists. A cached, unexpired session remains usable
  /// offline; evidence submission still waits for the server.
  Future<AuthSession?> restore({
    bool createGuestIfMissing = true,
    String? displayName,
  }) async {
    final stored = await _store.read();
    if (stored == null) {
      return createGuestIfMissing
          ? createGuest(displayName: displayName)
          : null;
    }

    try {
      final json = await _client.getObject('/auth/session');
      final refreshed = AuthSession.fromSessionJson(json, token: stored.token);
      await _store.write(refreshed);
      return refreshed;
    } on ApiException catch (error) {
      if (error.isUnauthenticated) {
        await _store.clear();
        return createGuestIfMissing
            ? createGuest(displayName: displayName)
            : null;
      }
      if (error.isRetryable && !stored.isExpired) {
        return stored;
      }
      if (stored.isExpired) {
        await _store.clear();
        return createGuestIfMissing
            ? createGuest(displayName: displayName)
            : null;
      }
      rethrow;
    }
  }

  Future<AuthSession> createGuest({String? displayName}) async {
    final body = <String, Object>{};
    final name = displayName?.trim();
    if (name != null && name.isNotEmpty) {
      body['display_name'] = name;
    }
    final json = await _client.postObject('/auth/guest', body: body);
    final session = AuthSession.fromGrant(json);
    await _store.write(session);
    return session;
  }

  Future<AuthSession> signIn({
    required String email,
    required String password,
  }) async {
    final json = await _client.postObject(
      '/auth/sign-in',
      body: {'email': email, 'password': password},
    );
    final session = AuthSession.fromGrant(json);
    await _store.write(session);
    return session;
  }

  /// Registration deliberately does not sign the learner in. The server returns
  /// the same accepted response whether or not the address already exists.
  Future<void> register({
    required String email,
    required String password,
  }) async {
    await _client.postObject(
      '/auth/register',
      body: {'email': email, 'password': password},
    );
  }

  Future<AuthSession> convertGuest({
    required String email,
    required String password,
    required String idempotencyKey,
  }) async {
    final current = await _store.read();
    if (current == null) {
      throw const ApiException(
        statusCode: 401,
        code: 'unauthenticated',
        message: 'A guest session is required for conversion.',
      );
    }
    final json = await _client.postObject(
      '/auth/guest/convert',
      body: {
        'email': email,
        'password': password,
        'idempotency_key': idempotencyKey,
      },
    );
    final converted = current.copyWith(
      guest: false,
      email: json['email'] as String? ?? email,
      learnerId: json['learner_id'] as String? ?? current.learnerId,
    );
    await _store.write(converted);
    return converted;
  }

  Future<void> signOut() async {
    try {
      await _client.postObject('/auth/sign-out', body: const {});
    } on ApiException {
      // The local credential is cleared even if the server cannot be reached;
      // the server-side session expires on its own schedule.
    } finally {
      await _store.clear();
    }
  }

  Future<void> forgotPassword(String email) async {
    await _client.postObject('/auth/password/forgot', body: {'email': email});
  }

  Future<void> resetPassword({
    required String token,
    required String password,
  }) async {
    await _client.postObject(
      '/auth/password/reset',
      body: {'token': token, 'password': password},
    );
    await _store.clear();
  }
}
