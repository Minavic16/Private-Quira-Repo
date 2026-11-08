import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';
import '../../core/design/subject_visuals.dart';

/// A subject's display-font glyph on a strong colour chip.
///
/// This replaces the old line-icon emblems so each subject owns its colour.
class SubjectEmblem extends StatelessWidget {
  const SubjectEmblem({
    required this.code,
    super.key,
    this.size = 42,
  });

  final String code;
  final double size;

  @override
  Widget build(BuildContext context) {
    final visual = subjectVisual(code);

    return AnimatedContainer(
      duration: QuiraMotion.scaled(context, QuiraMotion.standard),
      curve: QuiraMotion.move,
      width: size,
      height: size,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: visual.strong,
        borderRadius: BorderRadius.all(Radius.circular(size * 0.3)),
      ),
      child: FittedBox(
        fit: BoxFit.scaleDown,
        child: Padding(
          padding: EdgeInsets.symmetric(horizontal: size * 0.12),
          child: Text(
            visual.glyph,
            maxLines: 1,
            style: QuiraType.glyph.copyWith(
              fontSize: size * 0.42,
              color: visual.onStrong,
            ),
          ),
        ),
      ),
    );
  }
}
