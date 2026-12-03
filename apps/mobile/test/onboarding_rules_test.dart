import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/features/onboarding/domain/onboarding_profile.dart';
import 'package:quira_mobile/features/onboarding/domain/onboarding_rules.dart';
import 'package:quira_mobile/features/onboarding/domain/subject_catalogue.dart';

void main() {
  List<String> choose(Exam exam, List<String> codes) {
    var selection = OnboardingRules.reconcile(exam, const []);
    for (final code in codes) {
      final result = OnboardingRules.toggle(exam, selection, code);
      expect(result.changed, isTrue, reason: '$code should be selectable');
      selection = result.selection;
    }
    return selection;
  }

  group('JAMB UTME', () {
    test('starts with English Language and three places remaining', () {
      final view = OnboardingRules.describe(Exam.jamb, const []);

      expect(view.codes, ['ENG']);
      expect(view.total, 4);
      expect(view.count, 1);
      expect(view.remaining, 3);
      expect(view.complete, isFalse);
      expect(view.countLabel, '1 of 4 selected');
      expect(view.remainingLabel, 'Choose 3 more');
    });

    test('accepts exactly three additional subjects', () {
      final selection = choose(Exam.jamb, ['PHY', 'CHEM', 'BIO']);

      expect(selection, ['ENG', 'PHY', 'CHEM', 'BIO']);

      final view = OnboardingRules.describe(Exam.jamb, selection);
      expect(view.count, 4);
      expect(view.remaining, 0);
      expect(view.complete, isTrue);
      expect(view.remainingLabel, 'Subject selection complete');
    });

    test('refuses a fifth subject at the limit', () {
      final selection = choose(Exam.jamb, ['PHY', 'CHEM', 'BIO']);
      final result = OnboardingRules.toggle(Exam.jamb, selection, 'ECON');

      expect(result.changed, isFalse);
      expect(result.reason, ToggleReason.limit);
      expect(result.selection, selection);
    });

    test('compulsory English cannot be deselected', () {
      final result = OnboardingRules.toggle(Exam.jamb, ['ENG', 'PHY'], 'ENG');

      expect(result.changed, isFalse);
      expect(result.reason, ToggleReason.required);
      expect(result.selection, contains('ENG'));
    });
  });

  group('WAEC SSCE', () {
    test('starts with English Language and Mathematics', () {
      final view = OnboardingRules.describe(Exam.waec, const []);

      expect(view.codes, ['ENG', 'MATH']);
      expect(view.total, 9);
      expect(view.remaining, 7);
      expect(view.complete, isFalse);
      expect(view.countLabel, '2 of 9 selected');
    });

    test('accepts exactly seven additional subjects', () {
      final selection = choose(Exam.waec, [
        'PHY',
        'CHEM',
        'BIO',
        'ECON',
        'GOVT',
        'LIT',
        'COMM',
      ]);

      expect(selection, hasLength(9));
      expect(selection.take(2), ['ENG', 'MATH']);

      final view = OnboardingRules.describe(Exam.waec, selection);
      expect(view.complete, isTrue);
      expect(view.remainingLabel, 'Subject selection complete');
    });

    test('refuses an eighth additional subject', () {
      final selection = choose(Exam.waec, [
        'PHY',
        'CHEM',
        'BIO',
        'ECON',
        'GOVT',
        'LIT',
        'COMM',
      ]);
      final result = OnboardingRules.toggle(Exam.waec, selection, 'ACCT');

      expect(result.changed, isFalse);
      expect(result.reason, ToggleReason.limit);
      expect(result.selection, hasLength(9));
    });

    test('compulsory subjects cannot be deselected', () {
      for (final code in ['ENG', 'MATH']) {
        final result = OnboardingRules.toggle(Exam.waec, const [], code);
        expect(result.changed, isFalse, reason: '$code must stay locked');
        expect(result.reason, ToggleReason.required);
      }
    });
  });

  test('completion follows the required total for both examinations', () {
    final jambThree = choose(Exam.jamb, ['PHY', 'CHEM']);
    expect(OnboardingRules.describe(Exam.jamb, jambThree).complete, isFalse);

    final jambFour = OnboardingRules.toggle(Exam.jamb, jambThree, 'BIO');
    expect(
      OnboardingRules.describe(Exam.jamb, jambFour.selection).complete,
      isTrue,
    );

    final waecEight = choose(Exam.waec, [
      'PHY',
      'CHEM',
      'BIO',
      'ECON',
      'GOVT',
      'LIT',
    ]);
    expect(OnboardingRules.describe(Exam.waec, waecEight).complete, isFalse);

    final waecNine = OnboardingRules.toggle(Exam.waec, waecEight, 'COMM');
    expect(
      OnboardingRules.describe(Exam.waec, waecNine.selection).complete,
      isTrue,
    );
  });

  test('switching JAMB to WAEC preserves compatible optionals', () {
    final jamb = choose(Exam.jamb, ['PHY', 'CHEM', 'BIO']);
    final waec = OnboardingRules.reconcile(Exam.waec, jamb);

    expect(waec, ['ENG', 'MATH', 'PHY', 'CHEM', 'BIO']);
    expect(OnboardingRules.describe(Exam.waec, waec).remaining, 4);
  });

  test('switching WAEC to JAMB trims to four while keeping valid subjects', () {
    final waec = choose(Exam.waec, [
      'PHY',
      'CHEM',
      'BIO',
      'ECON',
      'GOVT',
      'LIT',
      'COMM',
    ]);
    final jamb = OnboardingRules.reconcile(Exam.jamb, waec);

    expect(jamb, ['ENG', 'MATH', 'PHY', 'CHEM']);
    expect(jamb, hasLength(4));
    expect(OnboardingRules.describe(Exam.jamb, jamb).complete, isTrue);
  });

  test('reconciliation removes duplicates and unknown subjects', () {
    final selection = OnboardingRules.reconcile(Exam.waec, [
      'PHY',
      'PHY',
      'ENG',
      'MATH',
      'PHY',
      'ASTROLOGY',
    ]);

    expect(selection, ['ENG', 'MATH', 'PHY']);
  });

  test('reconciliation caps untrusted storage at the examination total', () {
    final codes = SubjectCatalogue.all.take(15).map((s) => s.code).toList();
    final selection = OnboardingRules.reconcile(Exam.jamb, codes);

    expect(selection, hasLength(4));
    expect(selection, ['ENG', 'MATH', 'PHY', 'CHEM']);
  });

  test(
    'the visible subject list is unique and starts with compulsory subjects',
    () {
      for (final exam in Exam.values) {
        final names = OnboardingRules.visibleSubjects(exam);

        expect(names, hasLength(22));
        expect(names.map((subject) => subject.code).toSet(), hasLength(22));
        expect(
          names.take(exam.requiredCodes.length).map((subject) => subject.code),
          exam.requiredCodes,
        );

        for (final subject in SubjectCatalogue.all) {
          expect(
            names.any((entry) => entry.code == subject.code),
            isTrue,
            reason: '${subject.title} missing from ${exam.id}',
          );
        }
      }
    },
  );

  test('optional subjects can be removed', () {
    final selection = choose(Exam.jamb, ['PHY', 'CHEM']);
    final result = OnboardingRules.toggle(Exam.jamb, selection, 'PHY');

    expect(result.changed, isTrue);
    expect(result.reason, ToggleReason.removed);
    expect(result.selection, ['ENG', 'CHEM']);
  });

  test('name sanitising tolerates missing, empty and padded values', () {
    expect(OnboardingRules.sanitizeName(null), '');
    expect(OnboardingRules.sanitizeName(''), '');
    expect(OnboardingRules.sanitizeName('   '), '');
    expect(OnboardingRules.sanitizeName('  Ada   Obi  '), 'Ada Obi');
    expect(OnboardingRules.sanitizeName('x' * 200), hasLength(80));
  });

  test('unknown examination identifiers are rejected', () {
    expect(Exam.fromId('jamb'), Exam.jamb);
    expect(Exam.fromId('waec'), Exam.waec);
    expect(Exam.fromId('neco'), isNull);
    expect(Exam.fromId(''), isNull);
    expect(Exam.fromId(null), isNull);
  });

  group('profile integrity', () {
    test('repairs an incomplete completed flag', () {
      final profile = OnboardingProfile(
        name: 'Ada',
        exam: Exam.waec,
        subjectCodes: const ['PHY'],
        completed: true,
      );

      expect(profile.subjectCodes, ['ENG', 'MATH', 'PHY']);
      expect(profile.completed, isFalse);
    });

    test('keeps a valid completed profile', () {
      final profile = OnboardingProfile(
        name: '  Ada   Obi ',
        exam: Exam.jamb,
        subjectCodes: const ['PHY', 'CHEM', 'BIO', 'ECON'],
        completed: true,
      );

      expect(profile.name, 'Ada Obi');
      expect(profile.subjectCodes, ['ENG', 'PHY', 'CHEM', 'BIO']);
      expect(profile.completed, isTrue);
      expect(profile.displayName, 'Ada Obi');
      expect(profile.initial, 'A');
    });

    test('falls back to Learner when no name is stored', () {
      final profile = OnboardingProfile.empty();

      expect(profile.displayName, 'Learner');
      expect(profile.initial, 'L');
      expect(profile.completed, isFalse);
      expect(profile.subjectCodes, ['ENG']);
    });
  });
}
