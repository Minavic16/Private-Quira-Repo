import 'dart:async';

import 'package:flutter/foundation.dart';

import 'data/onboarding_repository.dart';
import 'domain/onboarding_profile.dart';
import 'domain/onboarding_rules.dart';
import 'domain/subject_catalogue.dart';

/// Owns the editable onboarding state and the persistence lifecycle.
///
/// First-run setup autosaves drafts so a restart restores the learner's work.
/// Editing an existing setup only writes when the learner explicitly saves;
/// backing out must not replace a valid profile with a partial draft.
class OnboardingController extends ChangeNotifier {
  OnboardingController({
    required OnboardingRepository repository,
    required OnboardingProfile initialProfile,
    bool autosaveDraft = true,
  })  : _repository = repository,
        _autosaveDraft = autosaveDraft,
        _name = initialProfile.name,
        _exam = initialProfile.exam,
        _codes = List<String>.of(initialProfile.subjectCodes);

  final OnboardingRepository _repository;
  final bool _autosaveDraft;

  String _name;
  Exam _exam;
  List<String> _codes;
  bool _saving = false;
  String? _error;
  OnboardingProfile? _savedProfile;
  Timer? _nameDebounce;
  Future<void> _saveQueue = Future<void>.value();
  bool _disposed = false;

  String get name => _name;

  Exam get exam => _exam;

  List<String> get subjectCodes => List<String>.unmodifiable(_codes);

  OnboardingSelection get selection => OnboardingRules.describe(_exam, _codes);

  bool get isComplete => selection.complete;

  bool get saving => _saving;

  String? get error => _error;

  OnboardingProfile? get savedProfile => _savedProfile;

  OnboardingProfile get draftProfile => OnboardingProfile(
        name: _name,
        exam: _exam,
        subjectCodes: _codes,
      );

  void updateName(String value) {
    final sanitized = OnboardingRules.sanitizeName(value);
    if (_name == sanitized) return;

    _name = sanitized;
    if (!_autosaveDraft) return;

    _nameDebounce?.cancel();
    _nameDebounce = Timer(const Duration(milliseconds: 350), () {
      _persistDraftNow();
    });
  }

  void selectExam(Exam exam) {
    if (_exam == exam) return;

    _exam = exam;
    _codes = OnboardingRules.reconcile(exam, _codes);
    notifyListeners();
    _persistDraftNow();
  }

  SubjectToggleResult toggleSubject(String code) {
    final result = OnboardingRules.toggle(_exam, _codes, code);
    if (!result.changed) return result;

    _codes = List<String>.of(result.selection);
    notifyListeners();
    _persistDraftNow();
    return result;
  }

  /// The exact message the interface should surface when a tap is refused.
  String refusalMessage(ToggleReason reason, String subjectCode) {
    return switch (reason) {
      ToggleReason.required =>
        '${SubjectCatalogue.titleOf(subjectCode)} is required for '
            '${_exam.label}.',
      ToggleReason.limit =>
        'You already have ${_exam.totalSubjects} subjects for ${_exam.label}. '
            'Remove one to choose another.',
      _ => '',
    };
  }

  /// Validates, persists and returns the completed profile. Returns null when
  /// the selection is incomplete or persistence failed.
  Future<OnboardingProfile?> complete() async {
    if (!isComplete) return null;

    _nameDebounce?.cancel();
    final profile = OnboardingProfile(
      name: _name,
      exam: _exam,
      subjectCodes: _codes,
      completed: true,
    );

    _saving = true;
    _error = null;
    notifyListeners();

    // Let any draft writes finish first so the final completed row wins.
    await _saveQueue;

    try {
      await _repository.save(profile);
      if (_disposed) return null;

      _savedProfile = profile;
      _saving = false;
      notifyListeners();
      return profile;
    } catch (_) {
      if (_disposed) return null;

      _saving = false;
      _error = 'Quira could not save your setup. Try again.';
      notifyListeners();
      return null;
    }
  }

  void clearError() {
    if (_error == null) return;
    _error = null;
    notifyListeners();
  }

  void _persistDraftNow() {
    if (!_autosaveDraft) return;

    _nameDebounce?.cancel();
    final profile = draftProfile;
    _saveQueue = _saveQueue.then((_) async {
      try {
        await _repository.save(profile);
        if (_disposed || _error == null) return;
        _error = null;
        notifyListeners();
      } catch (_) {
        if (_disposed) return;
        _error = 'Quira could not save your setup on this device.';
        notifyListeners();
      }
    });
  }

  @override
  void dispose() {
    _disposed = true;
    _nameDebounce?.cancel();
    super.dispose();
  }
}
