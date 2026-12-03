import '../../../core/network/api_client.dart';

/// Reads the public curriculum catalogue. The app uses subject codes only to
/// map the learner's saved setup to server-owned subject identifiers; it never
/// invents an identifier.
class CurriculumRepository {
  const CurriculumRepository(this._client);

  final ApiClient _client;

  Future<Map<String, String>> subjectIdsByCode() async {
    final json = await _client.getObject('/curriculum/subjects');
    final result = <String, String>{};
    final subjects = json['subjects'];
    if (subjects is! List) return result;
    for (final subject in subjects) {
      if (subject is! Map<String, dynamic>) continue;
      final code = subject['code'];
      final id = subject['id'];
      if (code is String && id is String && code.isNotEmpty && id.isNotEmpty) {
        result[code.toUpperCase()] = id;
      }
    }
    return result;
  }
}
