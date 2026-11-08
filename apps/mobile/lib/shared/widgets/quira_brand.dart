import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';

class QuiraWordmark extends StatelessWidget {
  const QuiraWordmark({
    super.key,
    this.size = 21,
    this.color = QuiraColors.ink,
    this.dotColor = QuiraColors.brown,
  });

  final double size;
  final Color color;
  final Color dotColor;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      label: 'Quira',
      header: true,
      child: ExcludeSemantics(
        child: Text.rich(
          TextSpan(
            children: [
              TextSpan(
                text: 'Quira',
                style: QuiraType.displaySmall.copyWith(
                  fontSize: size,
                  height: 1.05,
                  letterSpacing: -0.01 * size,
                  color: color,
                ),
              ),
              TextSpan(
                text: '.',
                style: QuiraType.displaySmall.copyWith(
                  fontSize: size,
                  height: 1.05,
                  letterSpacing: -0.01 * size,
                  color: dotColor,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class QuiraAvatar extends StatelessWidget {
  const QuiraAvatar({
    super.key,
    required this.initial,
    this.size = 42,
    this.background = QuiraColors.brown,
    this.foreground = QuiraColors.onBrown,
  });

  final String initial;
  final double size;
  final Color background;
  final Color foreground;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: size,
      height: size,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: background,
        shape: BoxShape.circle,
      ),
      child: Text(
        initial.toUpperCase(),
        style: QuiraType.titleMedium.copyWith(
          color: foreground,
          fontSize: size * 0.38,
        ),
      ),
    );
  }
}
