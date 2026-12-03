import 'dart:convert';

/// A bearer session granted by the Quira API.
///
/// The opaque [token] is only ever written to platform secure storage. It is
/// deliberately excluded from [toString] and from any queued payload.
class AuthSession {
  const AuthSession({
    required this.learnerId,
    required this.sessionId,
    required this.token,
    required this.guest,
    required this.roles,
    required this.expiresAt,
    this.email,
  });

  final String learnerId;
  final String sessionId;
  final String token;
  final bool guest;
  final List<String> roles;
  final String expiresAt;
  final String? email;

  bool get isExpired {
    final parsed = DateTime.tryParse(expiresAt);
    return parsed == null || !parsed.isAfter(DateTime.now().toUtc());
  }

  bool get canLearn => roles.contains('learner') || roles.isEmpty;

  AuthSession copyWith({
    String? learnerId,
    String? sessionId,
    String? token,
    bool? guest,
    List<String>? roles,
    String? expiresAt,
    String? email,
  }) {
    return AuthSession(
      learnerId: learnerId ?? this.learnerId,
      sessionId: sessionId ?? this.sessionId,
      token: token ?? this.token,
      guest: guest ?? this.guest,
      roles: roles ?? this.roles,
      expiresAt: expiresAt ?? this.expiresAt,
      email: email ?? this.email,
    );
  }

  factory AuthSession.fromGrant(Map<String, dynamic> json) {
    final token = json['token'] as String?;
    if (token == null || token.isEmpty) {
      throw const FormatException('session grant has no token');
    }
    return AuthSession(
      learnerId: _required(json, 'learner_id'),
      sessionId: _required(json, 'session_id'),
      token: token,
      guest: json['guest'] as bool? ?? false,
      roles: _stringList(json['roles']),
      expiresAt: _required(json, 'expires_at'),
    );
  }

  factory AuthSession.fromStoredJson(Map<String, dynamic> json) {
    final token = json['token'] as String?;
    if (token == null || token.isEmpty) {
      throw const FormatException('stored session has no token');
    }
    return AuthSession(
      learnerId: _required(json, 'learner_id'),
      sessionId: _required(json, 'session_id'),
      token: token,
      guest: json['guest'] as bool? ?? false,
      roles: _stringList(json['roles']),
      expiresAt: _required(json, 'expires_at'),
      email: json['email'] as String?,
    );
  }

  factory AuthSession.fromSessionJson(
    Map<String, dynamic> json, {
    required String token,
  }) {
    return AuthSession(
      learnerId: _required(json, 'learner_id'),
      sessionId: _required(json, 'session_id'),
      token: token,
      guest: json['guest'] as bool? ?? false,
      roles: _stringList(json['roles']),
      expiresAt: _required(json, 'expires_at'),
      email: json['email'] as String?,
    );
  }

  Map<String, dynamic> toStoredJson() => {
    'learner_id': learnerId,
    'session_id': sessionId,
    'token': token,
    'guest': guest,
    'roles': roles,
    'expires_at': expiresAt,
    if (email != null) 'email': email,
  };

  static String _required(Map<String, dynamic> json, String key) {
    final value = json[key];
    if (value is! String || value.isEmpty) {
      throw FormatException('session field $key is missing');
    }
    return value;
  }

  static List<String> _stringList(Object? value) {
    if (value is! List) return const [];
    return List<String>.unmodifiable(value.whereType<String>());
  }

  @override
  String toString() => 'AuthSession(learner: $learnerId, guest: $guest)';
}

String? encodeSession(AuthSession session) =>
    jsonEncode(session.toStoredJson());
