import { StreamLanguage, type StreamParser } from '@codemirror/language';
import { Tag, tags } from '@lezer/highlight';

// Presentation only, not a second Quix lexer. Keep keywords aligned with
// the language reference and let the interpreter report real errors.
const parser: StreamParser<null> = {
  startState: () => null,
  token(stream) {
    if (stream.sol() && stream.match(/^\d{6}(?= |$)/)) return 'lineLabel';
    if (stream.eatSpace()) return null;
    if (stream.match('//')) {
      stream.skipToEnd();
      return 'comment';
    }
    if (stream.match(/^"(?:[^"\\]|\\.)*(?:"|$)/)) return 'string';
    if (stream.match(/^\$[A-Za-z_][A-Za-z0-9_]*/)) return 'variableName';
    if (stream.match(/^(?:YES|NO|PERHAPS|NULL)\b/)) return 'bool';
    if (stream.match(/^(?:INTEGER|STRING|BOOLEAN|ARRAY|POINTER|EXCEPTION)\b/)) return 'typeName';
    if (stream.match(/^(?:IDENTIFICATION|DECLARATION|PROCEDURE|DIVISION|PROGRAM-ID|HEADER-ID|MODULE-ID|PROGRAM|INCLUDE|DECLARE|FUNCTION|RETURNS|RETURN|END|LET|SET|TO|OF|BY|VALUE|REF|REFERENCE|DISPLAY|ACCEPT|INPUT|INTO|EXIT|WITH|IF|THEN|OTHERWISE|PERFORM|VARYING|FROM|UNTIL|MATCH|ATTEMPT|CATCH|FINALLY|THROW|RUNTIME|ANY|HEADER|MODULE|IS|NOT|EQUAL)\b/)) return 'keyword';
    if (stream.match(/^(?:LENGTH|PHASE|MESSAGE|DIAGNOSTIC)\b/)) return 'builtin';
    if (stream.match(/^\d+/)) return 'number';
    if (stream.match(/^(?:=>|==|!=|<=|>=|::|[+×÷%.*&<>\-=])/)) return 'operator';
    if (stream.match(/^[A-Za-z_][A-Za-z0-9_]*/)) return 'name';
    stream.next();
    return null;
  },
};


export const labelTag = Tag.define();
export const quixLanguage = StreamLanguage.define({
  ...parser,
  tokenTable: { lineLabel: labelTag, builtin: tags.standard(tags.variableName) },
});
