import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:path/path.dart' as p;
import 'package:quira_mobile/core/database/app_database.dart';
import 'package:sqflite_common_ffi/sqflite_ffi.dart';

void main() {
  setUpAll(() {
    sqfliteFfiInit();
  });

  Future<AppDatabase> openDatabase() async {
    final database = await AppDatabase.open(
      path: inMemoryDatabasePath,
      factory: databaseFactoryFfi,
    );
    addTearDown(database.close);
    return database;
  }

  test('creates the phase four schema and seeded metadata', () async {
    final database = await openDatabase();

    expect(
      await database.readMetadata('schema_stage'),
      'phase_4_learning_integration',
    );
    expect(await database.readMetadata('installed_at'), isNotNull);
  });

  test('reads and replaces metadata values', () async {
    final database = await openDatabase();

    await database.writeMetadata('last_opened_at', '2026-10-30T00:00:00Z');
    expect(
      await database.readMetadata('last_opened_at'),
      '2026-10-30T00:00:00Z',
    );

    await database.writeMetadata('last_opened_at', '2026-10-31T00:00:00Z');
    expect(
      await database.readMetadata('last_opened_at'),
      '2026-10-31T00:00:00Z',
    );
  });

  test('returns null for unknown metadata', () async {
    final database = await openDatabase();

    expect(await database.readMetadata('missing'), isNull);
  });

  test('replaces the cached curriculum atomically', () async {
    final database = await openDatabase();

    await database.replaceCurriculumCache(
      subjects: [
        {
          'id': 'subject-1',
          'code': 'MATH',
          'title': 'Mathematics',
          'description': 'JAMB UTME Mathematics.',
          'exam_context': 'jamb_utme',
          'alignment_status': 'verified',
          'cdg_subject_id': 'sub.mathematics',
          'source_id': null,
        },
      ],
      topics: [
        {
          'id': 'topic-1',
          'subject_id': 'subject-1',
          'parent_topic_id': null,
          'code': 'ALG',
          'title': 'Algebra',
          'description': 'Equations and expressions.',
          'display_order': 1,
          'alignment_status': 'inferred',
          'cdg_ref': null,
        },
      ],
      objectives: [
        {
          'id': 'objective-1',
          'topic_id': 'topic-1',
          'code': 'ALG-01',
          'statement': 'Solve quadratic equations by factorisation.',
          'description': '',
          'cognitive_demand': 'apply',
          'task_complexity': 3,
          'complexity_rationale':
              'Requires selecting factors and checking roots.',
          'alignment_status': 'inferred',
          'cdg_ref': 'kc.quadratic_by_factorisation',
        },
      ],
      masteryCriteria: [
        {
          'id': 'criterion-1',
          'objective_id': 'objective-1',
          'dimension': 'procedural_competence',
          'criterion': 'Two independent correct solutions.',
          'required_evidence_count': 2,
          'required_distinct_sessions': 2,
          'minimum_delay_seconds': null,
          'requires_transfer_context': 0,
          'policy_version': 'mastery-policy-v1',
        },
      ],
    );

    final subjects = await database.readCachedSubjects();
    final topics = await database.readCachedTopics('subject-1');
    final objectives = await database.readCachedObjectives('topic-1');

    expect(subjects, hasLength(1));
    expect(subjects.first['alignment_status'], 'verified');
    expect(topics, hasLength(1));
    expect(topics.first['alignment_status'], 'inferred');
    expect(objectives, hasLength(1));
    expect(objectives.first['cognitive_demand'], 'apply');
    expect(objectives.first['task_complexity'], 3);
  });

  test(
    'queues and synchronises a response without losing its identity',
    () async {
      final database = await openDatabase();

      await database.enqueueResponse(
        localId: 'outbox-1',
        clientMutationId: 'client-mutation-0001',
        learnerId: 'learner-1',
        learningSessionId: 'session-1',
        questionVersionId: 'version-1',
        attemptNumber: 1,
        responseText: 'x = 2 or x = 3',
        selfReportedConfidence: 3,
      );

      final queued = await database.readQueuedResponse('client-mutation-0001');
      expect(queued, isNotNull);
      expect(queued!['state'], 'pending');
      expect(queued['attempt_count'], 0);
      expect(await database.pendingResponses(), hasLength(1));

      await database.markResponseSynced(
        clientMutationId: 'client-mutation-0001',
        serverResponseId: 'server-response-1',
      );

      final synced = await database.readQueuedResponse('client-mutation-0001');
      expect(synced!['state'], 'synced');
      expect(synced['server_response_id'], 'server-response-1');
      expect(synced['synced_at'], isNotNull);
      expect(await database.pendingResponses(), isEmpty);
    },
  );

  test('rejects duplicate client mutation identifiers', () async {
    final database = await openDatabase();

    Future<void> enqueue() {
      return database.enqueueResponse(
        localId: 'outbox-1',
        clientMutationId: 'client-mutation-0001',
        learnerId: 'learner-1',
        learningSessionId: 'session-1',
        questionVersionId: 'version-1',
        attemptNumber: 1,
        responseText: 'x = 2',
      );
    }

    await enqueue();
    await expectLater(enqueue(), throwsA(isA<Exception>()));
    expect(await database.pendingResponses(), hasLength(1));
  });

  test('records retryable failures and preserves conflicts', () async {
    final database = await openDatabase();

    await database.enqueueResponse(
      localId: 'outbox-1',
      clientMutationId: 'client-mutation-0001',
      learnerId: 'learner-1',
      learningSessionId: 'session-1',
      questionVersionId: 'version-1',
      attemptNumber: 1,
      responseText: 'x = 2',
    );

    await database.recordResponseFailure(
      clientMutationId: 'client-mutation-0001',
      errorCode: 'network_unavailable',
      errorDetail: 'No connection.',
      nextAttemptAt: '2026-10-30T12:05:00Z',
    );

    final retry = await database.readQueuedResponse('client-mutation-0001');
    expect(retry!['state'], 'pending');
    expect(retry['attempt_count'], 1);
    expect(retry['last_error_code'], 'network_unavailable');
    expect(retry['next_attempt_at'], '2026-10-30T12:05:00Z');

    await database.markResponseConflict(
      clientMutationId: 'client-mutation-0001',
      errorCode: 'response_conflict',
      errorDetail: 'The server has a different submitted answer.',
    );

    final conflict = await database.readQueuedResponse('client-mutation-0001');
    expect(conflict!['state'], 'conflict');
    expect(conflict['response_text'], 'x = 2');
    expect(conflict['last_error_code'], 'response_conflict');
    expect(await database.pendingResponses(), isEmpty);
  });

  test('persists sync cursors across reads', () async {
    final database = await openDatabase();

    expect(await database.readSyncCursor('curriculum'), isNull);

    await database.writeSyncCursor('curriculum', 'cursor-2026-10-30');
    expect(await database.readSyncCursor('curriculum'), 'cursor-2026-10-30');

    await database.writeSyncCursor('curriculum', 'cursor-2026-10-31');
    expect(await database.readSyncCursor('curriculum'), 'cursor-2026-10-31');
  });

  test('persists and replaces the onboarding profile atomically', () async {
    final database = await openDatabase();

    expect(await database.readOnboardingProfile(), isNull);
    expect(await database.readOnboardingSubjectCodes(), isEmpty);

    await database.writeOnboardingProfile(
      name: 'Ada Obi',
      examId: 'waec',
      subjectCodes: ['ENG', 'MATH', 'PHY'],
      completed: false,
    );

    final first = await database.readOnboardingProfile();
    expect(first, isNotNull);
    expect(first!['learner_name'], 'Ada Obi');
    expect(first['exam_id'], 'waec');
    expect(first['completed'], 0);
    expect(await database.readOnboardingSubjectCodes(), ['ENG', 'MATH', 'PHY']);

    await database.writeOnboardingProfile(
      name: '',
      examId: 'jamb',
      subjectCodes: ['ENG', 'PHY', 'CHEM', 'BIO'],
      completed: true,
    );

    final second = await database.readOnboardingProfile();
    expect(second!['learner_name'], '');
    expect(second['exam_id'], 'jamb');
    expect(second['completed'], 1);
    expect(await database.readOnboardingSubjectCodes(), [
      'ENG',
      'PHY',
      'CHEM',
      'BIO',
    ]);
  });

  test(
    'rejects an unsupported examination id at the database boundary',
    () async {
      final database = await openDatabase();

      await expectLater(
        database.writeOnboardingProfile(
          name: '',
          examId: 'neco',
          subjectCodes: ['ENG'],
          completed: false,
        ),
        throwsA(isA<Exception>()),
      );
      expect(await database.readOnboardingProfile(), isNull);
    },
  );

  test(
    'migrates a phase two database through onboarding to learning',
    () async {
      final directory = await Directory.systemTemp.createTemp('quira-db-v2');
      addTearDown(() => directory.delete(recursive: true));
      final path = p.join(directory.path, 'quira.db');

      final legacy = await databaseFactoryFfi.openDatabase(
        path,
        options: OpenDatabaseOptions(
          version: 2,
          onCreate: (db, version) async {
            await db.execute('''
            CREATE TABLE local_metadata (
              key TEXT PRIMARY KEY NOT NULL,
              value TEXT NOT NULL,
              updated_at TEXT NOT NULL
            )
          ''');
            // A real phase-two database already contains the outbox. The phase
            // four migration alters this table, so the fixture must include it.
            await db.execute('''
            CREATE TABLE response_outbox (
              id TEXT PRIMARY KEY NOT NULL,
              client_mutation_id TEXT NOT NULL UNIQUE,
              learner_id TEXT NOT NULL,
              learning_session_id TEXT NOT NULL,
              assessment_session_id TEXT,
              question_version_id TEXT NOT NULL,
              attempt_number INTEGER NOT NULL CHECK (attempt_number >= 1),
              response_text TEXT,
              selected_options_json TEXT NOT NULL DEFAULT '[]',
              self_reported_confidence INTEGER,
              contract_version TEXT NOT NULL,
              state TEXT NOT NULL DEFAULT 'pending',
              attempt_count INTEGER NOT NULL DEFAULT 0,
              next_attempt_at TEXT,
              last_error_code TEXT,
              last_error_detail TEXT,
              server_response_id TEXT,
              created_at TEXT NOT NULL,
              updated_at TEXT NOT NULL,
              synced_at TEXT
            )
          ''');
            await db.insert('local_metadata', {
              'key': 'schema_stage',
              'value': 'phase_2_offline_foundation',
              'updated_at': '2026-10-30T00:00:00Z',
            });
          },
        ),
      );
      await legacy.close();

      final database = await AppDatabase.open(
        path: path,
        factory: databaseFactoryFfi,
      );
      addTearDown(database.close);

      expect(
        await database.readMetadata('schema_stage'),
        'phase_4_learning_integration',
      );
      expect(await database.readOnboardingProfile(), isNull);
      expect(await database.readCachedDeliveryManifest('scope'), isNull);

      await database.writeOnboardingProfile(
        name: 'Ada',
        examId: 'waec',
        subjectCodes: ['ENG', 'MATH'],
        completed: false,
      );
      expect(await database.readOnboardingSubjectCodes(), ['ENG', 'MATH']);
    },
  );

  test('migrates a phase one database without recreating metadata', () async {
    final directory = await Directory.systemTemp.createTemp('quira-db-test');
    addTearDown(() => directory.delete(recursive: true));
    final path = p.join(directory.path, 'quira.db');

    final legacy = await databaseFactoryFfi.openDatabase(
      path,
      options: OpenDatabaseOptions(
        version: 1,
        onCreate: (db, version) async {
          await db.execute('''
            CREATE TABLE local_metadata (
              key TEXT PRIMARY KEY NOT NULL,
              value TEXT NOT NULL,
              updated_at TEXT NOT NULL
            )
          ''');
          await db.insert('local_metadata', {
            'key': 'schema_stage',
            'value': 'phase_1_foundation',
            'updated_at': '2026-10-30T00:00:00Z',
          });
          await db.insert('local_metadata', {
            'key': 'installed_at',
            'value': '2026-10-30T00:00:00Z',
            'updated_at': '2026-10-30T00:00:00Z',
          });
        },
      ),
    );
    await legacy.close();

    final database = await AppDatabase.open(
      path: path,
      factory: databaseFactoryFfi,
    );
    addTearDown(database.close);

    expect(
      await database.readMetadata('schema_stage'),
      'phase_4_learning_integration',
    );
    expect(await database.readMetadata('installed_at'), '2026-10-30T00:00:00Z');

    await database.enqueueResponse(
      localId: 'outbox-1',
      clientMutationId: 'client-mutation-0001',
      learnerId: 'learner-1',
      learningSessionId: 'session-1',
      questionVersionId: 'version-1',
      attemptNumber: 1,
      responseText: 'x = 2',
    );
    expect(await database.pendingResponses(), hasLength(1));
  });
  test(
    'caches delivery manifests and lesson state without answer keys',
    () async {
      final database = await openDatabase();

      await database.cacheDeliveryManifest(
        scopeKey: 'channel=stable;subject=subject-1',
        manifestJson: '{"manifest_version":"quira.content.delivery.v1"}',
        contentHash: List.filled(64, 'a').join(),
      );
      final cached = await database.readCachedDeliveryManifest(
        'channel=stable;subject=subject-1',
      );
      expect(cached, isNotNull);
      expect(cached!['content_hash'], List.filled(64, 'a').join());
      expect(cached['manifest_json'], isNot(contains('answer_key')));

      await database.cacheLessonState(
        sessionId: 'session-1',
        payloadJson: '{"reason":"current_step"}',
      );
      final lesson = await database.readCachedLessonState('session-1');
      expect(lesson, isNotNull);
      expect(lesson!['payload_json'], contains('current_step'));
    },
  );

  test('queues a learning response with its step id', () async {
    final database = await openDatabase();

    await database.enqueueResponse(
      localId: 'outbox-1',
      clientMutationId: 'client-mutation-learning',
      learnerId: 'learner-1',
      learningSessionId: 'session-1',
      questionVersionId: 'version-1',
      stepId: 'check-1',
      attemptNumber: 1,
      responseText: '1/2',
    );

    final queued = await database.readQueuedResponse(
      'client-mutation-learning',
    );
    expect(queued, isNotNull);
    expect(queued!['step_id'], 'check-1');
    expect(queued['response_text'], '1/2');
  });
}
