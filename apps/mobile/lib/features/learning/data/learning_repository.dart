import 'dart:convert';
import 'dart:math';

import '../../../core/auth/auth_repository.dart';
import '../../../core/database/app_database.dart';
import '../../../core/network/api_client.dart';
import '../domain/learning_models.dart';

const String contentDeliverySchemaVersion = 'quira.content.delivery.v1';

/// Raised after a learner response has been durably queued because the server
/// is unreachable. It is not a failed answer and must never be shown as one.
class ResponseQueuedOffline implements Exception {
  const ResponseQueuedOffline(this.clientMutationId);

  final String clientMutationId;

  @override
  String toString() => 'ResponseQueuedOffline($clientMutationId)';
}

abstract class LearningRepository {
  Future<DeliveryManifest?> delivery(DeliveryScope scope);

  Future<LessonSession> startLesson({
    required String packageId,
    required String packageVersion,
    required String lessonId,
  });

  Future<LessonSession> getSession(String sessionId);

  Future<BaselineResult> submitBaseline({
    required String sessionId,
    required List<String> questionVersionIds,
    required bool skipped,
  });

  Future<NextStep> nextStep(String sessionId);

  Future<NextStep?> cachedNextStep(String sessionId);

  Future<Submission> submitResponse({
    required String sessionId,
    required StepView step,
    String? responseText,
    List<String> selectedOptions,
    int? selfReportedConfidence,
  });

  Future<NextStep> completeStep({
    required String sessionId,
    required String stepId,
  });

  Future<LessonSession> pause(String sessionId);

  Future<LessonSession> resume(String sessionId);

  Future<LessonSession> complete(String sessionId);

  Future<ProgressSummary> progress();

  Future<void> syncPendingResponses();
}

class HttpLearningRepository implements LearningRepository {
  HttpLearningRepository({
    required ApiClient client,
    required AppDatabase database,
    required AuthRepository auth,
    Random? random,
  }) : _client = client,
       _database = database,
       _auth = auth,
       _random = random ?? Random.secure();

  final ApiClient _client;
  final AppDatabase _database;
  final AuthRepository _auth;
  final Random _random;

  @override
  Future<DeliveryManifest?> delivery(DeliveryScope scope) async {
    try {
      final response = await _client.getObjectWithBody(
        '/content/delivery',
        query: scope.toQuery(),
      );
      final manifest = DeliveryManifest.fromJson(response.data);
      await _database.cacheDeliveryManifest(
        scopeKey: scope.key,
        manifestJson: response.rawBody,
        contentHash: manifest.contentHash,
      );
      return manifest;
    } on ApiException catch (error) {
      if (error.statusCode == 404) return null;
      if (!error.isRetryable) rethrow;
      final cached = await _database.readCachedDeliveryManifest(scope.key);
      if (cached == null) rethrow;
      final raw = cached['manifest_json'];
      if (raw is! String) rethrow;
      final decoded = jsonDecode(raw);
      if (decoded is! Map<String, dynamic>) rethrow;
      return DeliveryManifest.fromJson(decoded);
    }
  }

  @override
  Future<LessonSession> startLesson({
    required String packageId,
    required String packageVersion,
    required String lessonId,
  }) async {
    final json = await _client.postObject(
      '/learning/sessions',
      body: {
        'package_id': packageId,
        'package_version': packageVersion,
        'lesson_id': lessonId,
      },
    );
    return LessonSession.fromJson(json);
  }

  @override
  Future<LessonSession> getSession(String sessionId) async {
    final json = await _client.getObject(
      '/learning/sessions/${Uri.encodeComponent(sessionId)}',
    );
    return LessonSession.fromJson(json);
  }

  @override
  Future<BaselineResult> submitBaseline({
    required String sessionId,
    required List<String> questionVersionIds,
    required bool skipped,
  }) async {
    final json = await _client.postObject(
      '/learning/sessions/${Uri.encodeComponent(sessionId)}/baseline',
      body: {'question_version_ids': questionVersionIds, 'skipped': skipped},
    );
    return BaselineResult.fromJson(json);
  }

  @override
  Future<NextStep> nextStep(String sessionId) async {
    final response = await _client.getObjectWithBody(
      '/learning/sessions/${Uri.encodeComponent(sessionId)}/next',
    );
    final next = NextStep.fromJson(response.data);
    await _database.cacheLessonState(
      sessionId: sessionId,
      payloadJson: response.rawBody,
    );
    return next;
  }

  @override
  Future<NextStep?> cachedNextStep(String sessionId) async {
    final row = await _database.readCachedLessonState(sessionId);
    final raw = row?['payload_json'];
    if (raw is! String) return null;
    try {
      final decoded = jsonDecode(raw);
      if (decoded is! Map<String, dynamic>) return null;
      return NextStep.fromJson(decoded);
    } on FormatException {
      return null;
    }
  }

  @override
  Future<Submission> submitResponse({
    required String sessionId,
    required StepView step,
    String? responseText,
    List<String> selectedOptions = const [],
    int? selfReportedConfidence,
  }) async {
    final session = await _auth.current();
    if (session == null) {
      throw const ApiException(
        statusCode: 401,
        code: 'unauthenticated',
        message: 'A learner session is required.',
      );
    }
    final questionVersionId = step.question?.questionVersionId;
    if (questionVersionId == null || questionVersionId.isEmpty) {
      throw const FormatException('question version is missing');
    }
    final mutationId = _newId();
    final nextAttemptAt = _nextAttemptAt(0);
    await _database.enqueueResponse(
      localId: _newId(),
      clientMutationId: mutationId,
      learnerId: session.learnerId,
      learningSessionId: sessionId,
      questionVersionId: questionVersionId,
      stepId: step.stepId,
      attemptNumber: step.attemptCount + 1,
      responseText: responseText,
      selectedOptions: selectedOptions,
      selfReportedConfidence: selfReportedConfidence,
    );

    try {
      final json = await _client.postObject(
        '/learning/sessions/${Uri.encodeComponent(sessionId)}/responses',
        body: {
          'step_id': step.stepId,
          if (responseText != null && responseText.trim().isNotEmpty)
            'response_text': responseText,
          if (selectedOptions.isNotEmpty) 'selected_options': selectedOptions,
          if (selfReportedConfidence != null)
            'self_reported_confidence': selfReportedConfidence,
          'idempotency_key': mutationId,
        },
      );
      final submission = Submission.fromJson(json);
      await _database.markResponseSynced(
        clientMutationId: mutationId,
        serverResponseId: submission.responseId,
      );
      return submission;
    } on ApiException catch (error) {
      if (error.isRetryable || error.statusCode == 0) {
        await _database.recordResponseFailure(
          clientMutationId: mutationId,
          errorCode: error.code,
          errorDetail: _safeErrorDetail(error),
          nextAttemptAt: nextAttemptAt,
        );
        throw ResponseQueuedOffline(mutationId);
      }
      if (error.statusCode == 409) {
        await _database.markResponseConflict(
          clientMutationId: mutationId,
          errorCode: error.code,
          errorDetail: _safeErrorDetail(error),
        );
      } else {
        await _database.markResponseRejected(
          clientMutationId: mutationId,
          errorCode: error.code,
          errorDetail: _safeErrorDetail(error),
        );
      }
      rethrow;
    }
  }

  @override
  Future<NextStep> completeStep({
    required String sessionId,
    required String stepId,
  }) async {
    final response = await _client.postObjectWithBody(
      '/learning/sessions/${Uri.encodeComponent(sessionId)}/steps/'
      '${Uri.encodeComponent(stepId)}/complete',
    );
    final next = NextStep.fromJson(response.data);
    await _database.cacheLessonState(
      sessionId: sessionId,
      payloadJson: response.rawBody,
    );
    return next;
  }

  @override
  Future<LessonSession> pause(String sessionId) =>
      _sessionAction(sessionId, 'pause');

  @override
  Future<LessonSession> resume(String sessionId) =>
      _sessionAction(sessionId, 'resume');

  @override
  Future<LessonSession> complete(String sessionId) =>
      _sessionAction(sessionId, 'complete');

  Future<LessonSession> _sessionAction(String sessionId, String action) async {
    final json = await _client.postObject(
      '/learning/sessions/${Uri.encodeComponent(sessionId)}/$action',
      body: const {},
    );
    return LessonSession.fromJson(json);
  }

  @override
  Future<ProgressSummary> progress() async {
    final json = await _client.getObject('/learning/progress');
    return ProgressSummary.fromJson(json);
  }

  /// Drains the durable outbox. A row is only sent under the learner id that
  /// originally created it; if the stored session changed, the row is retained
  /// and marked as a conflict rather than reassigned.
  @override
  Future<void> syncPendingResponses() async {
    final session = await _auth.current();
    if (session == null) return;
    final rows = await _database.pendingResponses();
    for (final row in rows) {
      final mutationId = row['client_mutation_id'] as String?;
      final learnerId = row['learner_id'] as String?;
      final sessionId = row['learning_session_id'] as String?;
      final stepId = row['step_id'] as String?;
      final attemptCount = (row['attempt_count'] as int?) ?? 0;
      if (mutationId == null || sessionId == null || stepId == null) {
        if (mutationId != null) {
          await _database.markResponseRejected(
            clientMutationId: mutationId,
            errorCode: 'invalid_outbox_row',
            errorDetail: 'The queued response is missing its session or step.',
          );
        }
        continue;
      }
      if (learnerId != session.learnerId) {
        await _database.markResponseConflict(
          clientMutationId: mutationId,
          errorCode: 'learner_mismatch',
          errorDetail:
              'This response belongs to a different learner session. It was '
              'not sent and has not been reassigned.',
        );
        continue;
      }

      final selected = _decodeOptions(row['selected_options_json']);
      try {
        final json = await _client.postObject(
          '/learning/sessions/${Uri.encodeComponent(sessionId)}/responses',
          body: {
            'step_id': stepId,
            if (row['response_text'] is String &&
                (row['response_text'] as String).trim().isNotEmpty)
              'response_text': row['response_text'],
            if (selected.isNotEmpty) 'selected_options': selected,
            if (row['self_reported_confidence'] is int)
              'self_reported_confidence': row['self_reported_confidence'],
            'idempotency_key': mutationId,
          },
        );
        final responseId = json['response_id'];
        if (responseId is! String || responseId.isEmpty) {
          throw const FormatException('synced response has no id');
        }
        await _database.markResponseSynced(
          clientMutationId: mutationId,
          serverResponseId: responseId,
        );
      } on ApiException catch (error) {
        if (error.isUnauthenticated) {
          await _database.recordResponseFailure(
            clientMutationId: mutationId,
            errorCode: error.code,
            errorDetail: _safeErrorDetail(error),
            nextAttemptAt: _nextAttemptAt(attemptCount),
          );
          return;
        }
        if (error.isRetryable || error.statusCode == 0) {
          await _database.recordResponseFailure(
            clientMutationId: mutationId,
            errorCode: error.code,
            errorDetail: _safeErrorDetail(error),
            nextAttemptAt: _nextAttemptAt(attemptCount),
          );
          continue;
        }
        if (error.statusCode == 409) {
          await _database.markResponseConflict(
            clientMutationId: mutationId,
            errorCode: error.code,
            errorDetail: _safeErrorDetail(error),
          );
        } else {
          await _database.markResponseRejected(
            clientMutationId: mutationId,
            errorCode: error.code,
            errorDetail: _safeErrorDetail(error),
          );
        }
      } on FormatException catch (error) {
        await _database.markResponseRejected(
          clientMutationId: mutationId,
          errorCode: 'invalid_response',
          errorDetail: error.message,
        );
      }
    }
  }

  String _newId() {
    final bytes = List<int>.generate(16, (_) => _random.nextInt(256));
    final buffer = StringBuffer();
    for (final byte in bytes) {
      buffer.write(byte.toRadixString(16).padLeft(2, '0'));
    }
    return buffer.toString();
  }

  String _nextAttemptAt(int attemptCount) {
    final seconds = min(300, 5 * (1 << min(attemptCount, 6)));
    return DateTime.now()
        .toUtc()
        .add(Duration(seconds: seconds))
        .toIso8601String();
  }

  List<String> _decodeOptions(Object? value) {
    if (value is! String || value.isEmpty) return const [];
    try {
      final decoded = jsonDecode(value);
      if (decoded is List) return decoded.whereType<String>().toList();
    } on FormatException {
      return const [];
    }
    return const [];
  }

  String _safeErrorDetail(ApiException error) {
    // Problem details never contain credentials. Keep the check anyway so a
    // future error body cannot accidentally persist a token or email.
    final detail = error.message;
    if (detail.contains('Bearer ') || detail.contains('@')) {
      return 'The server rejected the request.';
    }
    return detail;
  }
}
