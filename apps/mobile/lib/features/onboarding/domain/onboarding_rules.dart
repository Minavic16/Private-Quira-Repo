import 'dart:math' as math;

import 'subject_catalogue.dart';

enum ToggleReason { added, removed, required, limit, unknown }

class SubjectToggleResult {
  const SubjectToggleResult({
    required this.selection,
    required this.changed,
    required this.reason,
  });

  final List<String> selection;
  final bool changed;
  final ToggleReason reason;
}

class OnboardingSelection {
  const OnboardingSelection({
    required this.exam,
    required this.codes,
    required this.count,
    required this.total,
    required this.remaining,
  });

  final Exam exam;
  final List<String> codes;
  final int count;
  final int total;
  final int remaining;

  bool get complete => count == total;

  String get countLabel => '$count of $total selected';

  String get remainingLabel {
    if (remaining == 0) return 'Subject selection complete';
    return remaining == 1 ? 'Choose 1 more' : 'Choose $remaining more';
  }

  bool isSelected(String code) => codes.contains(code);

  bool isRequired(String code) => exam.requiredCodes.contains(code);
}

/// Pure JAMB/WAEC selection rules.
///
/// The interface and the tests both use these functions, so the approved
/// behaviour cannot drift between rendering and validation.
abstract final class OnboardingRules {
  static List<String> requiredCodes(Exam exam) {
    return List<String>.unmodifiable(exam.requiredCodes);
  }

  /// Compulsory subjects first, then the rest of the catalogue once. The list
  /// is identical for both examinations in length and order apart from WAEC's
  /// additional compulsory Mathematics moving up next to English.
  static List<Subject> visibleSubjects(Exam exam) {
    final required = <Subject>[];
    for (final code in exam.requiredCodes) {
      final subject = SubjectCatalogue.find(code);
      if (subject != null) required.add(subject);
    }
    return List<Subject>.unmodifiable([
      ...required,
      ...SubjectCatalogue.all.where(
        (subject) => !exam.requiredCodes.contains(subject.code),
      ),
    ]);
  }

  /// Forces compulsory subjects, removes duplicates and unknown codes,
  /// preserves compatible choices in order and never exceeds the exam total.
  static List<String> reconcile(Exam exam, Iterable<String> previous) {
    final selection = <String>[];

    for (final code in exam.requiredCodes) {
      if (!selection.contains(code)) selection.add(code);
    }

    for (final code in previous) {
      if (selection.length >= exam.totalSubjects) break;
      if (!SubjectCatalogue.contains(code)) continue;
      if (selection.contains(code)) continue;
      selection.add(code);
    }

    return List<String>.unmodifiable(selection);
  }

  static SubjectToggleResult toggle(
    Exam exam,
    Iterable<String> selected,
    String code,
  ) {
    final current = reconcile(exam, selected);

    if (exam.requiredCodes.contains(code)) {
      return SubjectToggleResult(
        selection: current,
        changed: false,
        reason: ToggleReason.required,
      );
    }

    if (!SubjectCatalogue.contains(code)) {
      return SubjectToggleResult(
        selection: current,
        changed: false,
        reason: ToggleReason.unknown,
      );
    }

    if (current.contains(code)) {
      return SubjectToggleResult(
        selection: List<String>.unmodifiable(
          current.where((item) => item != code),
        ),
        changed: true,
        reason: ToggleReason.removed,
      );
    }

    if (current.length >= exam.totalSubjects) {
      return SubjectToggleResult(
        selection: current,
        changed: false,
        reason: ToggleReason.limit,
      );
    }

    return SubjectToggleResult(
      selection: List<String>.unmodifiable([...current, code]),
      changed: true,
      reason: ToggleReason.added,
    );
  }

  /// Everything the interface needs to render one onboarding state.
  static OnboardingSelection describe(Exam exam, Iterable<String> selected) {
    final codes = reconcile(exam, selected);
    final total = exam.totalSubjects;
    final count = math.min(codes.length, total);

    return OnboardingSelection(
      exam: exam,
      codes: codes,
      count: count,
      total: total,
      remaining: math.max(total - count, 0),
    );
  }

  /// Trims, collapses whitespace and caps the optional name at 80 code points.
  /// A missing name is always valid and never blocks completion.
  static String sanitizeName(String? value) {
    if (value == null) return '';
    final cleaned = value.replaceAll(RegExp(r'\s+'), ' ').trim();
    final runes = cleaned.runes.toList(growable: false);
    if (runes.length <= 80) return cleaned;
    return String.fromCharCodes(runes.take(80));
  }
}
