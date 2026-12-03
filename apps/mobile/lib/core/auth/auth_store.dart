import 'dart:convert';

import 'package:flutter_secure_storage/flutter_secure_storage.dart';

import 'auth_session.dart';

/// Persists the bearer session in platform secure storage.
///
/// Never use `SharedPreferences`, a plain file or SQLite for the token. The
/// whole session record is stored as one value so a token can never be read
/// without the learner identity it belongs to.
abstract class AuthSessionStore {
  Future<AuthSession?> read();
  Future<void> write(AuthSession session);
  Future<void> clear();
}

class SecureAuthSessionStore implements AuthSessionStore {
  SecureAuthSessionStore({
    FlutterSecureStorage? storage,
    this.key = 'quira.auth.session.v1',
  }) : _storage = storage ?? const FlutterSecureStorage();

  final FlutterSecureStorage _storage;
  final String key;

  @override
  Future<AuthSession?> read() async {
    final value = await _storage.read(key: key);
    if (value == null || value.isEmpty) return null;
    try {
      final decoded = jsonDecode(value);
      if (decoded is! Map<String, dynamic>) return null;
      return AuthSession.fromStoredJson(decoded);
    } on FormatException {
      // A corrupt record is discarded rather than trusted.
      await clear();
      return null;
    }
  }

  @override
  Future<void> write(AuthSession session) {
    return _storage.write(key: key, value: jsonEncode(session.toStoredJson()));
  }

  @override
  Future<void> clear() => _storage.delete(key: key);
}

/// In-memory store for tests and for environments where secure storage is not
/// available. Production startup must use [SecureAuthSessionStore].
class MemoryAuthSessionStore implements AuthSessionStore {
  AuthSession? _session;

  MemoryAuthSessionStore([this._session]);

  @override
  Future<AuthSession?> read() async => _session;

  @override
  Future<void> write(AuthSession session) async => _session = session;

  @override
  Future<void> clear() async => _session = null;
}
