import 'dart:convert';

import 'package:path/path.dart' as p;
import 'package:sqflite/sqflite.dart' as sqflite;

/// The on-device relational store.
///
/// Phase 2 adds a read-through curriculum cache, a durable response outbox and
/// sync cursors. Phase 3 adds the learner's onboarding profile. These tables
/// make offline capture and setup possible without making the device an
/// authority on evidence, diagnosis or mastery. The sync engine that drains
/// the outbox and resolves conflicts belongs to a later phase.
class AppDatabase {
  AppDatabase._(this._database);

  static const int schemaVersion = 4;
  static const String schemaStage = 'phase_4_learning_integration';

  final sqflite.Database _database;

  /// Opens (and creates or migrates) the local database.
  ///
  /// [factory] is injectable so tests can use `sqflite_common_ffi` without
  /// changing production behaviour.
  static Future<AppDatabase> open({
    String? path,
    String databaseName = 'quira.db',
    sqflite.DatabaseFactory? factory,
  }) async {
    final databaseFactory = factory ?? sqflite.databaseFactory;
    final databasePath =
        path ?? p.join(await databaseFactory.getDatabasesPath(), databaseName);

    final database = await databaseFactory.openDatabase(
      databasePath,
      options: sqflite.OpenDatabaseOptions(
        version: schemaVersion,
        onConfigure: (db) async {
          await db.execute('PRAGMA foreign_keys = ON');
        },
        onCreate: _onCreate,
        onUpgrade: _onUpgrade,
      ),
    );

    return AppDatabase._(database);
  }

  static Future<void> _onCreate(sqflite.Database db, int version) async {
    await _createPhaseOne(db);
    await _createPhaseTwo(db);
    await _createOnboarding(db);
    await _createLearningIntegration(db);

    final now = DateTime.now().toUtc().toIso8601String();
    await db.insert('local_metadata', {
      'key': 'schema_stage',
      'value': schemaStage,
      'updated_at': now,
    });
    await db.insert('local_metadata', {
      'key': 'installed_at',
      'value': now,
      'updated_at': now,
    });
  }

  static Future<void> _onUpgrade(
    sqflite.Database db,
    int oldVersion,
    int newVersion,
  ) async {
    if (oldVersion < 2 && newVersion >= 2) {
      await _createPhaseTwo(db);
    }
    if (oldVersion < 3 && newVersion >= 3) {
      await _createOnboarding(db);
    }
    if (oldVersion < 4 && newVersion >= 4) {
      await _createLearningIntegration(db);
    }

    if (newVersion == schemaVersion) {
      await _setMetadata(db, 'schema_stage', schemaStage);
      return;
    }

    // Failing loudly is safer than silently opening a database whose shape
    // does not match the code. Each future version must add its own step.
    throw StateError(
      'No local migration registered from schema $oldVersion to $newVersion.',
    );
  }

  static Future<void> _createPhaseOne(sqflite.Database db) async {
    await db.execute('''
      CREATE TABLE local_metadata (
        key TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL,
        updated_at TEXT NOT NULL
      )
    ''');
  }

  static Future<void> _createPhaseTwo(sqflite.Database db) async {
    await db.execute('''
      CREATE TABLE cached_subjects (
        id TEXT PRIMARY KEY NOT NULL,
        code TEXT NOT NULL UNIQUE,
        title TEXT NOT NULL,
        description TEXT NOT NULL DEFAULT '',
        exam_context TEXT,
        alignment_status TEXT NOT NULL
          CHECK (alignment_status IN ('verified', 'inferred', 'unverified')),
        cdg_subject_id TEXT,
        source_id TEXT,
        cached_at TEXT NOT NULL
      )
    ''');

    await db.execute('''
      CREATE TABLE cached_topics (
        id TEXT PRIMARY KEY NOT NULL,
        subject_id TEXT NOT NULL
          REFERENCES cached_subjects(id) ON DELETE CASCADE,
        parent_topic_id TEXT
          REFERENCES cached_topics(id) ON DELETE CASCADE,
        code TEXT NOT NULL,
        title TEXT NOT NULL,
        description TEXT NOT NULL DEFAULT '',
        display_order INTEGER NOT NULL DEFAULT 0
          CHECK (display_order >= 0),
        alignment_status TEXT NOT NULL
          CHECK (alignment_status IN ('verified', 'inferred', 'unverified')),
        cdg_ref TEXT,
        cached_at TEXT NOT NULL,
        UNIQUE (subject_id, code)
      )
    ''');

    await db.execute('''
      CREATE INDEX cached_topics_subject_idx
        ON cached_topics (subject_id, display_order)
    ''');

    await db.execute('''
      CREATE TABLE cached_objectives (
        id TEXT PRIMARY KEY NOT NULL,
        topic_id TEXT NOT NULL
          REFERENCES cached_topics(id) ON DELETE CASCADE,
        code TEXT NOT NULL,
        statement TEXT NOT NULL,
        description TEXT NOT NULL DEFAULT '',
        cognitive_demand TEXT NOT NULL
          CHECK (cognitive_demand IN (
            'remember', 'understand', 'apply', 'analyze', 'evaluate', 'create'
          )),
        task_complexity INTEGER NOT NULL
          CHECK (task_complexity BETWEEN 1 AND 5),
        complexity_rationale TEXT NOT NULL,
        alignment_status TEXT NOT NULL
          CHECK (alignment_status IN ('verified', 'inferred', 'unverified')),
        cdg_ref TEXT,
        cached_at TEXT NOT NULL,
        UNIQUE (topic_id, code)
      )
    ''');

    await db.execute('''
      CREATE INDEX cached_objectives_topic_idx
        ON cached_objectives (topic_id, code)
    ''');

    await db.execute('''
      CREATE TABLE cached_mastery_criteria (
        id TEXT PRIMARY KEY NOT NULL,
        objective_id TEXT NOT NULL
          REFERENCES cached_objectives(id) ON DELETE CASCADE,
        dimension TEXT NOT NULL
          CHECK (dimension IN (
            'conceptual_understanding', 'procedural_competence', 'application',
            'analysis_reasoning', 'transfer', 'retention',
            'independence_reliability'
          )),
        criterion TEXT NOT NULL,
        required_evidence_count INTEGER NOT NULL
          CHECK (required_evidence_count >= 1),
        required_distinct_sessions INTEGER NOT NULL
          CHECK (required_distinct_sessions >= 1),
        minimum_delay_seconds INTEGER
          CHECK (minimum_delay_seconds IS NULL OR minimum_delay_seconds > 0),
        requires_transfer_context INTEGER NOT NULL
          CHECK (requires_transfer_context IN (0, 1)),
        policy_version TEXT NOT NULL,
        cached_at TEXT NOT NULL,
        UNIQUE (objective_id, dimension, policy_version),
        CHECK (required_distinct_sessions <= required_evidence_count),
        CHECK (dimension <> 'retention' OR minimum_delay_seconds IS NOT NULL),
        CHECK (dimension <> 'transfer' OR requires_transfer_context = 1)
      )
    ''');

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
        self_reported_confidence INTEGER
          CHECK (self_reported_confidence BETWEEN 1 AND 5),
        contract_version TEXT NOT NULL,
        state TEXT NOT NULL DEFAULT 'pending'
          CHECK (state IN (
            'pending', 'in_flight', 'synced', 'rejected', 'conflict'
          )),
        attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
        next_attempt_at TEXT,
        last_error_code TEXT,
        last_error_detail TEXT,
        server_response_id TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        synced_at TEXT,
        CHECK (
          (response_text IS NOT NULL AND length(trim(response_text)) > 0)
          OR selected_options_json <> '[]'
        ),
        CHECK (state <> 'synced' OR server_response_id IS NOT NULL)
      )
    ''');

    await db.execute('''
      CREATE INDEX response_outbox_pending_idx
        ON response_outbox (state, next_attempt_at, created_at)
    ''');

    await db.execute('''
      CREATE TABLE sync_state (
        key TEXT PRIMARY KEY NOT NULL,
        cursor TEXT,
        last_synced_at TEXT,
        updated_at TEXT NOT NULL
      )
    ''');
  }

  static Future<void> _createOnboarding(sqflite.Database db) async {
    await db.execute('''
      CREATE TABLE onboarding_profile (
        id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
        learner_name TEXT NOT NULL DEFAULT '',
        exam_id TEXT NOT NULL CHECK (exam_id IN ('jamb', 'waec')),
        completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
        updated_at TEXT NOT NULL
      )
    ''');

    await db.execute('''
      CREATE TABLE onboarding_subjects (
        subject_code TEXT PRIMARY KEY NOT NULL,
        position INTEGER NOT NULL CHECK (position >= 0)
      )
    ''');

    await db.execute('''
      CREATE INDEX onboarding_subjects_position_idx
        ON onboarding_subjects (position)
    ''');
  }

  /// Schema 4 stores only server-owned delivery data and the identifiers
  /// needed to replay a queued learner response. It never stores answer keys,
  /// mastery decisions or an AI conclusion.
  static Future<void> _createLearningIntegration(sqflite.Database db) async {
    await db.execute('''
      CREATE TABLE cached_delivery_manifests (
        scope_key TEXT PRIMARY KEY NOT NULL,
        manifest_json TEXT NOT NULL,
        content_hash TEXT NOT NULL,
        cached_at TEXT NOT NULL
      )
    ''');

    await db.execute('''
      CREATE TABLE cached_lesson_states (
        session_id TEXT PRIMARY KEY NOT NULL,
        payload_json TEXT NOT NULL,
        cached_at TEXT NOT NULL
      )
    ''');

    await db.execute('ALTER TABLE response_outbox ADD COLUMN step_id TEXT');
  }

  static Future<void> _setMetadata(
    sqflite.DatabaseExecutor db,
    String key,
    String value,
  ) async {
    await db.insert('local_metadata', {
      'key': key,
      'value': value,
      'updated_at': DateTime.now().toUtc().toIso8601String(),
    }, conflictAlgorithm: sqflite.ConflictAlgorithm.replace);
  }

  Future<String?> readMetadata(String key) async {
    final rows = await _database.query(
      'local_metadata',
      columns: ['value'],
      where: 'key = ?',
      whereArgs: [key],
      limit: 1,
    );

    if (rows.isEmpty) {
      return null;
    }
    return rows.first['value'] as String?;
  }

  Future<void> writeMetadata(String key, String value) async {
    await _setMetadata(_database, key, value);
  }

  /// Returns the singleton onboarding row, or null before the learner has
  /// started setup. Subject codes are read separately and ordered by position.
  Future<Map<String, Object?>?> readOnboardingProfile() async {
    final rows = await _database.query(
      'onboarding_profile',
      where: 'id = 1',
      limit: 1,
    );
    return rows.isEmpty ? null : rows.first;
  }

  Future<List<String>> readOnboardingSubjectCodes() async {
    final rows = await _database.query(
      'onboarding_subjects',
      columns: ['subject_code'],
      orderBy: 'position, subject_code',
    );
    return List<String>.unmodifiable(
      rows.map((row) => row['subject_code'] as String),
    );
  }

  /// Replaces the learner's setup atomically. The profile row and its ordered
  /// subject choices always move together.
  Future<void> writeOnboardingProfile({
    required String name,
    required String examId,
    required List<String> subjectCodes,
    required bool completed,
  }) async {
    final now = DateTime.now().toUtc().toIso8601String();

    await _database.transaction((transaction) async {
      await transaction.insert('onboarding_profile', {
        'id': 1,
        'learner_name': name,
        'exam_id': examId,
        'completed': completed ? 1 : 0,
        'updated_at': now,
      }, conflictAlgorithm: sqflite.ConflictAlgorithm.replace);

      await transaction.delete('onboarding_subjects');
      for (var position = 0; position < subjectCodes.length; position += 1) {
        await transaction.insert('onboarding_subjects', {
          'subject_code': subjectCodes[position],
          'position': position,
        });
      }
    });
  }

  /// Replaces the local curriculum cache in one transaction.
  ///
  /// The cache is disposable: curriculum facts are owned by the server and may
  /// be replaced wholesale when a newer snapshot is fetched.
  Future<void> replaceCurriculumCache({
    required List<Map<String, Object?>> subjects,
    required List<Map<String, Object?>> topics,
    required List<Map<String, Object?>> objectives,
    List<Map<String, Object?>> masteryCriteria = const [],
  }) async {
    final cachedAt = DateTime.now().toUtc().toIso8601String();

    await _database.transaction((transaction) async {
      await transaction.delete('cached_mastery_criteria');
      await transaction.delete('cached_objectives');
      await transaction.delete('cached_topics');
      await transaction.delete('cached_subjects');

      for (final subject in subjects) {
        await transaction.insert('cached_subjects', {
          ...subject,
          'cached_at': cachedAt,
        });
      }
      for (final topic in topics) {
        await transaction.insert('cached_topics', {
          ...topic,
          'cached_at': cachedAt,
        });
      }
      for (final objective in objectives) {
        await transaction.insert('cached_objectives', {
          ...objective,
          'cached_at': cachedAt,
        });
      }
      for (final criterion in masteryCriteria) {
        await transaction.insert('cached_mastery_criteria', {
          ...criterion,
          'cached_at': cachedAt,
        });
      }
    });
  }

  Future<List<Map<String, Object?>>> readCachedSubjects() {
    return _database.query('cached_subjects', orderBy: 'title, id');
  }

  Future<List<Map<String, Object?>>> readCachedTopics(String subjectId) {
    return _database.query(
      'cached_topics',
      where: 'subject_id = ?',
      whereArgs: [subjectId],
      orderBy: 'display_order, code',
    );
  }

  Future<List<Map<String, Object?>>> readCachedObjectives(String topicId) {
    return _database.query(
      'cached_objectives',
      where: 'topic_id = ?',
      whereArgs: [topicId],
      orderBy: 'code',
    );
  }

  /// Queues a learner response for later synchronisation.
  ///
  /// The client mutation identifier is the idempotency key. Repeating the same
  /// enqueue operation must not create a second outbox row.
  Future<void> enqueueResponse({
    required String localId,
    required String clientMutationId,
    required String learnerId,
    required String learningSessionId,
    String? assessmentSessionId,
    required String questionVersionId,
    String? stepId,
    required int attemptNumber,
    String? responseText,
    List<String> selectedOptions = const [],
    int? selfReportedConfidence,
    String contractVersion = 'quira.response.v1',
  }) async {
    final hasText = responseText != null && responseText.trim().isNotEmpty;
    if (!hasText && selectedOptions.isEmpty) {
      throw ArgumentError('a queued response needs an answer');
    }
    if (attemptNumber < 1) {
      throw ArgumentError.value(
        attemptNumber,
        'attemptNumber',
        'must be at least 1',
      );
    }
    if (selfReportedConfidence != null &&
        (selfReportedConfidence < 1 || selfReportedConfidence > 5)) {
      throw ArgumentError.value(
        selfReportedConfidence,
        'selfReportedConfidence',
        'must be between 1 and 5',
      );
    }

    final now = DateTime.now().toUtc().toIso8601String();
    await _database.insert('response_outbox', {
      'id': localId,
      'client_mutation_id': clientMutationId,
      'learner_id': learnerId,
      'learning_session_id': learningSessionId,
      'assessment_session_id': assessmentSessionId,
      'question_version_id': questionVersionId,
      'step_id': stepId,
      'attempt_number': attemptNumber,
      'response_text': responseText,
      'selected_options_json': jsonEncode(selectedOptions),
      'self_reported_confidence': selfReportedConfidence,
      'contract_version': contractVersion,
      'state': 'pending',
      'attempt_count': 0,
      'created_at': now,
      'updated_at': now,
    });
  }

  Future<Map<String, Object?>?> readQueuedResponse(
    String clientMutationId,
  ) async {
    final rows = await _database.query(
      'response_outbox',
      where: 'client_mutation_id = ?',
      whereArgs: [clientMutationId],
      limit: 1,
    );
    return rows.isEmpty ? null : rows.first;
  }

  Future<List<Map<String, Object?>>> pendingResponses({int limit = 50}) {
    return _database.query(
      'response_outbox',
      where: "state IN ('pending', 'in_flight')",
      orderBy: 'created_at, id',
      limit: limit,
    );
  }

  /// Marks a queued response as accepted by the server. The server response ID
  /// is retained so the local row can be reconciled after reconnecting.
  Future<void> markResponseSynced({
    required String clientMutationId,
    required String serverResponseId,
  }) async {
    final now = DateTime.now().toUtc().toIso8601String();
    final updated = await _database.update(
      'response_outbox',
      {
        'state': 'synced',
        'server_response_id': serverResponseId,
        'synced_at': now,
        'updated_at': now,
        'last_error_code': null,
        'last_error_detail': null,
        'next_attempt_at': null,
      },
      where: 'client_mutation_id = ?',
      whereArgs: [clientMutationId],
    );
    if (updated == 0) {
      throw StateError('No queued response for $clientMutationId');
    }
  }

  /// Records a retryable failure without discarding the learner's response.
  Future<void> recordResponseFailure({
    required String clientMutationId,
    required String errorCode,
    required String errorDetail,
    required String nextAttemptAt,
  }) async {
    final rows = await _database.query(
      'response_outbox',
      columns: ['attempt_count'],
      where: 'client_mutation_id = ?',
      whereArgs: [clientMutationId],
      limit: 1,
    );
    if (rows.isEmpty) {
      throw StateError('No queued response for $clientMutationId');
    }
    final attemptCount = (rows.first['attempt_count'] as int) + 1;
    await _database.update(
      'response_outbox',
      {
        'state': 'pending',
        'attempt_count': attemptCount,
        'last_error_code': errorCode,
        'last_error_detail': errorDetail,
        'next_attempt_at': nextAttemptAt,
        'updated_at': DateTime.now().toUtc().toIso8601String(),
      },
      where: 'client_mutation_id = ?',
      whereArgs: [clientMutationId],
    );
  }

  /// Marks a queued response as conflicting. The local answer is preserved for
  /// review; it is never overwritten by the server's version.
  Future<void> markResponseConflict({
    required String clientMutationId,
    required String errorCode,
    required String errorDetail,
  }) async {
    final now = DateTime.now().toUtc().toIso8601String();
    final updated = await _database.update(
      'response_outbox',
      {
        'state': 'conflict',
        'last_error_code': errorCode,
        'last_error_detail': errorDetail,
        'updated_at': now,
      },
      where: 'client_mutation_id = ?',
      whereArgs: [clientMutationId],
    );
    if (updated == 0) {
      throw StateError('No queued response for $clientMutationId');
    }
  }

  Future<String?> readSyncCursor(String key) async {
    final rows = await _database.query(
      'sync_state',
      columns: ['cursor'],
      where: 'key = ?',
      whereArgs: [key],
      limit: 1,
    );
    return rows.isEmpty ? null : rows.first['cursor'] as String?;
  }

  Future<void> writeSyncCursor(String key, String? cursor) async {
    final now = DateTime.now().toUtc().toIso8601String();
    await _database.insert('sync_state', {
      'key': key,
      'cursor': cursor,
      'last_synced_at': now,
      'updated_at': now,
    }, conflictAlgorithm: sqflite.ConflictAlgorithm.replace);
  }

  /// Caches the latest server delivery manifest for a scope. The cache is
  /// disposable and is replaced atomically; content remains server-owned.
  Future<void> cacheDeliveryManifest({
    required String scopeKey,
    required String manifestJson,
    required String contentHash,
  }) async {
    await _database.insert('cached_delivery_manifests', {
      'scope_key': scopeKey,
      'manifest_json': manifestJson,
      'content_hash': contentHash,
      'cached_at': DateTime.now().toUtc().toIso8601String(),
    }, conflictAlgorithm: sqflite.ConflictAlgorithm.replace);
  }

  Future<Map<String, Object?>?> readCachedDeliveryManifest(
    String scopeKey,
  ) async {
    final rows = await _database.query(
      'cached_delivery_manifests',
      where: 'scope_key = ?',
      whereArgs: [scopeKey],
      limit: 1,
    );
    return rows.isEmpty ? null : rows.first;
  }

  Future<void> cacheLessonState({
    required String sessionId,
    required String payloadJson,
  }) async {
    await _database.insert('cached_lesson_states', {
      'session_id': sessionId,
      'payload_json': payloadJson,
      'cached_at': DateTime.now().toUtc().toIso8601String(),
    }, conflictAlgorithm: sqflite.ConflictAlgorithm.replace);
  }

  Future<Map<String, Object?>?> readCachedLessonState(String sessionId) async {
    final rows = await _database.query(
      'cached_lesson_states',
      where: 'session_id = ?',
      whereArgs: [sessionId],
      limit: 1,
    );
    return rows.isEmpty ? null : rows.first;
  }

  /// Marks a response as permanently rejected by server validation. The local
  /// answer is retained; it is never deleted or silently rewritten.
  Future<void> markResponseRejected({
    required String clientMutationId,
    required String errorCode,
    required String errorDetail,
  }) async {
    final updated = await _database.update(
      'response_outbox',
      {
        'state': 'rejected',
        'last_error_code': errorCode,
        'last_error_detail': errorDetail,
        'updated_at': DateTime.now().toUtc().toIso8601String(),
      },
      where: 'client_mutation_id = ?',
      whereArgs: [clientMutationId],
    );
    if (updated == 0) {
      throw StateError('No queued response for $clientMutationId');
    }
  }

  Future<void> close() => _database.close();
}
