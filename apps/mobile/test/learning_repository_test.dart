import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/core/auth/auth_repository.dart';
import 'package:quira_mobile/core/auth/auth_session.dart';
import 'package:quira_mobile/core/auth/auth_store.dart';
import 'package:quira_mobile/core/database/app_database.dart';
import 'package:quira_mobile/core/network/api_client.dart';
import 'package:quira_mobile/features/learning/data/learning_repository.dart';
import 'package:quira_mobile/features/learning/domain/learning_models.dart';
import 'package:sqflite_common_ffi/sqflite_ffi.dart';

import 'support/fake_api.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(sqfliteFfiInit);

  final baseUrl = Uri.parse('https://api.example.com/api/v1');
  const expiresAt = '2099-01-01T00:00:00Z';

  AuthSession session({String learnerId = 'learner-one'}) {
    return AuthSession(
      learnerId: learnerId,
      sessionId: 'session-one',
      token: 'token-one',
      guest: true,
      roles: const ['learner'],
      expiresAt: expiresAt,
    );
  }

  Future<(AppDatabase, AuthRepository)> setup({
    required FakeApiTransport transport,
    String learnerId = 'learner-one',
  }) async {
    final database = await AppDatabase.open(
      path: inMemoryDatabasePath,
      factory: databaseFactoryFfi,
    );
    addTearDown(database.close);
    final store = MemoryAuthSessionStore(session(learnerId: learnerId));
    final auth = AuthRepository(
      client: ApiClient(
        baseUrl: baseUrl,
        transport: transport,
        tokenProvider: () async => (await store.read())?.token,
      ),
      store: store,
    );
    return (database, auth);
  }

  StepView questionStep() {
    return const StepView(
      stepId: 'check-1',
      stepIndex: 3,
      stepType: 'question',
      purpose: 'Check the idea',
      objectiveIds: ['objective-one'],
      required: true,
      status: 'active',
      attemptCount: 0,
      hintLevel: 0,
      feedbackPolicy: 'deterministic',
      assetIds: [],
      question: QuestionView(
        questionType: 'single_choice',
        stem: 'Which fraction is shaded?',
        cognitiveDemand: 'understand',
        questionVersionId: 'version-one',
      ),
    );
  }

  Map<String, Object?> submissionJson() => {
    'response_id': 'response-one',
    'evidence_id': 'evidence-one',
    'feedback': {
      'answer_class': 'correct',
      'message': 'Yes. One of two equal parts is one half.',
      'source': 'deterministic',
    },
    'step': {
      'step_id': 'check-1',
      'status': 'completed',
      'attempt_count': 1,
      'hint_level': 0,
    },
    'next_step_id': 'practice-1',
    'session_status': 'in_progress',
  };

  test('submits a response with the queued idempotency key', () async {
    final transport = FakeApiTransport((request) async {
      expect(request.method, 'POST');
      expect(
        request.uri.path,
        '/api/v1/learning/sessions/session-one/responses',
      );
      final body = request.jsonBody;
      expect(body['step_id'], 'check-1');
      expect(body['response_text'], '1/2');
      expect(body['idempotency_key'], isNotEmpty);
      return jsonResponse(200, submissionJson());
    });
    final (database, auth) = await setup(transport: transport);
    final repository = HttpLearningRepository(
      client: ApiClient(
        baseUrl: baseUrl,
        transport: transport,
        tokenProvider: () async => (await auth.current())?.token,
      ),
      database: database,
      auth: auth,
    );

    final result = await repository.submitResponse(
      sessionId: 'session-one',
      step: questionStep(),
      responseText: '1/2',
    );

    expect(result.feedback.isCorrect, isTrue);
    expect(result.nextStepId, 'practice-1');
    final mutation = transport.requests.single.jsonBody['idempotency_key'];
    final stored = await database.readQueuedResponse(mutation as String);
    expect(stored!['state'], 'synced');
    expect(stored['server_response_id'], 'response-one');
  });

  test('queues an offline answer durably and sends it once', () async {
    var offline = true;
    final transport = FakeApiTransport((request) async {
      if (offline) {
        throw const ApiException(
          statusCode: 0,
          code: 'network_unavailable',
          message: 'offline',
        );
      }
      return jsonResponse(200, submissionJson());
    });
    final (database, auth) = await setup(transport: transport);
    final repository = HttpLearningRepository(
      client: ApiClient(
        baseUrl: baseUrl,
        transport: transport,
        tokenProvider: () async => (await auth.current())?.token,
      ),
      database: database,
      auth: auth,
    );

    await expectLater(
      repository.submitResponse(
        sessionId: 'session-one',
        step: questionStep(),
        responseText: '1/2',
      ),
      throwsA(isA<ResponseQueuedOffline>()),
    );

    final pending = await database.pendingResponses();
    expect(pending, hasLength(1));
    expect(pending.single['step_id'], 'check-1');
    expect(pending.single['attempt_count'], 1);
    final mutation = pending.single['client_mutation_id'] as String;

    offline = false;
    await repository.syncPendingResponses();

    expect(transport.requests, hasLength(2));
    expect(transport.requests.last.jsonBody['idempotency_key'], mutation);
    final synced = await database.readQueuedResponse(mutation);
    expect(synced!['state'], 'synced');
    expect(synced['server_response_id'], 'response-one');
  });

  test('never reassigns a queued answer to a different learner', () async {
    final transport = FakeApiTransport((request) async {
      fail('a mismatched answer must not reach the server');
    });
    final (database, auth) = await setup(transport: transport);
    final repository = HttpLearningRepository(
      client: ApiClient(
        baseUrl: baseUrl,
        transport: transport,
        tokenProvider: () async => (await auth.current())?.token,
      ),
      database: database,
      auth: auth,
    );

    await database.enqueueResponse(
      localId: 'outbox-1',
      clientMutationId: 'mutation-one',
      learnerId: 'learner-other',
      learningSessionId: 'session-one',
      questionVersionId: 'version-one',
      stepId: 'check-1',
      attemptNumber: 1,
      responseText: '1/2',
    );

    await repository.syncPendingResponses();

    expect(transport.requests, isEmpty);
    final row = await database.readQueuedResponse('mutation-one');
    expect(row!['state'], 'conflict');
    expect(row['last_error_code'], 'learner_mismatch');
  });

  test(
    'serves a cached delivery manifest when the server is unreachable',
    () async {
      var offline = false;
      final manifest = {
        'manifest_version': 'quira.content.delivery.v1',
        'release_id': 'release-one',
        'channel': 'stable',
        'scope': {
          'channel': 'stable',
          'locale': 'en-NG',
          'schema_version': 'quira.content.delivery.v1',
          'platform': 'android',
        },
        'generated_at': '2026-12-02T10:00:00Z',
        'packages': [
          {
            'package_id': 'package-one',
            'package_version': '1.0.0',
            'content_hash': List.filled(64, 'a').join(),
            'package_kind': 'lesson',
            'title': 'Synthetic fractions',
            'lesson_ids': ['lesson-one'],
            'question_version_ids': ['version-one'],
            'asset_ids': <String>[],
          },
        ],
        'assets': <Object>[],
        'dependency_closure': <String>[],
        'content_hash': List.filled(64, 'b').join(),
      };
      final transport = FakeApiTransport((request) async {
        if (offline) {
          throw const ApiException(
            statusCode: 0,
            code: 'network_unavailable',
            message: 'offline',
          );
        }
        return jsonResponse(200, manifest);
      });
      final (database, auth) = await setup(transport: transport);
      final repository = HttpLearningRepository(
        client: ApiClient(
          baseUrl: baseUrl,
          transport: transport,
          tokenProvider: () async => (await auth.current())?.token,
        ),
        database: database,
        auth: auth,
      );
      const scope = DeliveryScope(
        channel: 'stable',
        locale: 'en-NG',
        schemaVersion: contentDeliverySchemaVersion,
        platform: 'android',
      );

      final online = await repository.delivery(scope);
      expect(online!.lessons, hasLength(1));
      expect(online.lessons.single.title, 'Synthetic fractions');

      offline = true;
      final cached = await repository.delivery(scope);
      expect(cached, isNotNull);
      expect(cached!.lessons.single.packageId, 'package-one');
    },
  );
}
