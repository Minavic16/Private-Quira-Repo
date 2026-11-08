/// The examinations Quira currently supports and their approved subject rules.
enum Exam {
  jamb(
    id: 'jamb',
    label: 'JAMB UTME',
    shortLabel: 'JAMB',
    subtitle: 'University admission',
    requiredCodes: ['ENG'],
    totalSubjects: 4,
  ),
  waec(
    id: 'waec',
    label: 'WAEC SSCE',
    shortLabel: 'WAEC',
    subtitle: 'Senior certificate',
    requiredCodes: ['ENG', 'MATH'],
    totalSubjects: 9,
  );

  const Exam({
    required this.id,
    required this.label,
    required this.shortLabel,
    required this.subtitle,
    required this.requiredCodes,
    required this.totalSubjects,
  });

  final String id;
  final String label;
  final String shortLabel;
  final String subtitle;
  final List<String> requiredCodes;
  final int totalSubjects;

  static Exam? fromId(String? id) {
    for (final exam in values) {
      if (exam.id == id) return exam;
    }
    return null;
  }
}

/// A subject in Quira's setup catalogue.
///
/// This is a stable, on-device catalogue used to collect a learner's subject
/// choices. It is not an examination eligibility or subject-combination
/// authority; eligibility rules must come from the domain service when that
/// data is available.
class Subject {
  const Subject(this.code, this.title);

  final String code;
  final String title;

  @override
  bool operator ==(Object other) {
    return other is Subject && other.code == code;
  }

  @override
  int get hashCode => code.hashCode;
}

abstract final class SubjectCatalogue {
  /// Ordered so the first-run list feels deliberate rather than alphabetical.
  static const List<Subject> all = [
    Subject('ENG', 'English Language'),
    Subject('MATH', 'Mathematics'),
    Subject('PHY', 'Physics'),
    Subject('CHEM', 'Chemistry'),
    Subject('BIO', 'Biology'),
    Subject('ECON', 'Economics'),
    Subject('GOVT', 'Government'),
    Subject('LIT', 'Literature in English'),
    Subject('COMM', 'Commerce'),
    Subject('ACCT', 'Accounting'),
    Subject('GEO', 'Geography'),
    Subject('AGRIC', 'Agricultural Science'),
    Subject('COMP', 'Computer Studies'),
    Subject('HIST', 'History'),
    Subject('CIVIC', 'Civic Education'),
    Subject('FMATH', 'Further Mathematics'),
    Subject('CRS', 'Christian Religious Studies'),
    Subject('IRS', 'Islamic Studies'),
    Subject('FREN', 'French'),
    Subject('ART', 'Visual Arts'),
    Subject('MUS', 'Music'),
    Subject('HOME', 'Home Economics'),
  ];

  static final Map<String, Subject> _byCode = {
    for (final subject in all) subject.code: subject,
  };

  static Subject? find(String code) => _byCode[code];

  static bool contains(String code) => _byCode.containsKey(code);

  static String titleOf(String code) => _byCode[code]?.title ?? code;
}
