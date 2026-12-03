import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/features/onboarding/domain/onboarding_profile.dart';
import 'package:quira_mobile/features/onboarding/domain/onboarding_rules.dart';
import 'package:quira_mobile/features/onboarding/domain/subject_catalogue.dart';
import 'package:quira_mobile/features/onboarding/onboarding_controller.dart';

import 'support/fakes.dart';

void main() {
  OnboardingController controllerFor(
    MemoryOnboardingRepository repository, {
    OnboardingProfile? profile,
    bool autosaveDraft = true,
  }) {
    final controller = OnboardingController(
      repository: repository,
      initialProfile: profile ?? OnboardingProfile.empty(),
      autosaveDraft: autosaveDraft,
    );
    addTearDown(controller.dispose);
    return controller;
  }

  test('starts from the repaired initial profile', () {
    final controller = controllerFor(MemoryOnboardingRepository());

    expect(controller.exam, Exam.jamb);
    expect(controller.subjectCodes, ['ENG']);
    expect(controller.selection.countLabel, '1 of 4 selected');
    expect(controller.isComplete, isFalse);
    expect(controller.saving, isFalse);
    expect(controller.error, isNull);
  });

  test('autosaves drafts after selecting subjects', () async {
    final repository = MemoryOnboardingRepository();
    final controller = controllerFor(repository);

    controller.toggleSubject('PHY');
    controller.toggleSubject('CHEM');
    await Future<void>.delayed(const Duration(milliseconds: 20));

    expect(controller.subjectCodes, ['ENG', 'PHY', 'CHEM']);
    expect(repository.stored, isNotNull);
    expect(repository.stored!.completed, isFalse);
    expect(repository.stored!.subjectCodes, ['ENG', 'PHY', 'CHEM']);
  });

  test(
    'switching examination reconciles and autosaves the new selection',
    () async {
      final repository = MemoryOnboardingRepository();
      final controller = controllerFor(repository);

      controller.toggleSubject('PHY');
      controller.toggleSubject('CHEM');
      controller.toggleSubject('BIO');
      controller.selectExam(Exam.waec);
      await Future<void>.delayed(const Duration(milliseconds: 20));

      expect(controller.exam, Exam.waec);
      expect(controller.subjectCodes, ['ENG', 'MATH', 'PHY', 'CHEM', 'BIO']);
      expect(controller.selection.countLabel, '5 of 9 selected');
      expect(repository.stored!.exam, Exam.waec);
    },
  );

  test('refuses compulsory and overflow taps with accurate messages', () {
    final controller = controllerFor(MemoryOnboardingRepository());

    final required = controller.toggleSubject('ENG');
    expect(required.changed, isFalse);
    expect(required.reason, ToggleReason.required);
    expect(
      controller.refusalMessage(required.reason, 'ENG'),
      'English Language is required for JAMB UTME.',
    );

    controller.toggleSubject('PHY');
    controller.toggleSubject('CHEM');
    controller.toggleSubject('BIO');
    final limit = controller.toggleSubject('ECON');

    expect(limit.changed, isFalse);
    expect(limit.reason, ToggleReason.limit);
    expect(
      controller.refusalMessage(limit.reason, 'ECON'),
      contains('already have 4 subjects'),
    );
  });

  test('debounces the optional name into the saved draft', () async {
    final repository = MemoryOnboardingRepository();
    final controller = controllerFor(repository);

    controller.updateName('  Ada   Obi ');
    expect(controller.name, 'Ada Obi');
    expect(repository.stored, isNull);

    await Future<void>.delayed(const Duration(milliseconds: 450));

    expect(repository.stored, isNotNull);
    expect(repository.stored!.name, 'Ada Obi');
  });

  test('does not save an incomplete profile', () async {
    final repository = MemoryOnboardingRepository();
    final controller = controllerFor(repository);

    final result = await controller.complete();

    expect(result, isNull);
    expect(repository.stored, isNull);
    expect(controller.saving, isFalse);
  });

  test('saves a completed profile and exposes it', () async {
    final repository = MemoryOnboardingRepository();
    final controller = controllerFor(repository);

    controller.updateName('Ada Obi');
    controller.toggleSubject('PHY');
    controller.toggleSubject('CHEM');
    controller.toggleSubject('BIO');

    final result = await controller.complete();

    expect(result, isNotNull);
    expect(result!.completed, isTrue);
    expect(result.subjectCodes, ['ENG', 'PHY', 'CHEM', 'BIO']);
    expect(controller.savedProfile, result);
    expect(repository.stored, result);
    expect(controller.saving, isFalse);
  });

  test('surfaces a save failure and recovers on retry', () async {
    final repository = MemoryOnboardingRepository()..failSave = true;
    final controller = controllerFor(repository);

    controller.toggleSubject('PHY');
    controller.toggleSubject('CHEM');
    controller.toggleSubject('BIO');
    await Future<void>.delayed(const Duration(milliseconds: 20));

    expect(controller.error, isNotNull);
    expect(repository.stored, isNull);

    repository.failSave = false;
    final result = await controller.complete();

    expect(result, isNotNull);
    expect(controller.error, isNull);
    expect(controller.savedProfile, result);
    expect(repository.stored, result);
  });

  test('edit mode does not persist partial drafts', () async {
    final existing = OnboardingProfile(
      name: 'Ada',
      exam: Exam.jamb,
      subjectCodes: const ['PHY', 'CHEM', 'BIO'],
      completed: true,
    );
    final repository = MemoryOnboardingRepository(stored: existing);
    final controller = controllerFor(
      repository,
      profile: existing,
      autosaveDraft: false,
    );

    controller.selectExam(Exam.waec);
    controller.toggleSubject('ECON');
    controller.toggleSubject('GOVT');
    controller.toggleSubject('LIT');
    controller.toggleSubject('COMM');
    controller.updateName('Grace');
    await Future<void>.delayed(const Duration(milliseconds: 450));

    expect(repository.saveCount, 0);
    expect(repository.stored, existing);

    final result = await controller.complete();
    expect(result, isNotNull);
    expect(repository.saveCount, 1);
    expect(repository.stored!.name, 'Grace');
    expect(repository.stored!.exam, Exam.waec);
    expect(repository.stored!.subjectCodes, hasLength(9));
  });
}
