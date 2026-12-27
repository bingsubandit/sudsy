<?php

// Prints nikic/PHP-Parser's tree of each file in $argv, positions and the spelling of strings and arrays left
// out (a string is its value, array() is []), one JSON line per file: {"tree": ..., "comments": [...]} or
// {"error": ...}. Comments come from PHP's own tokenizer.
require getenv('FIRSTUSE_TOOLS') . '/php-parser/vendor/autoload.php';

use PhpParser\Node;

function walk($n)
{
    if ($n instanceof Node\Name) {
        return ['Name', $n->toString()];
    }
    if ($n instanceof Node) {
        $out = [$n->getType()];
        foreach ($n->getSubNodeNames() as $k) {
            $v = $n->$k;
            // (a member without a visibility is public: `var $a` is `public $a`)
            if ($k === 'flags' && is_int($v) && ($v & 7) === 0 && ($n instanceof Node\Stmt\Property || $n instanceof Node\Stmt\ClassMethod || $n instanceof Node\Stmt\ClassConst)) {
                $v |= 1;
            }
            // (a trailing comma of a destructuring list reads as an empty last slot, which assigns nothing)
            if ($k === 'items' && is_array($v) && ($n instanceof Node\Expr\List_ || $n instanceof Node\Expr\Array_) && end($v) === null && $v) {
                array_pop($v);
            }
            $out[] = walk($v);
        }
        return $out;
    }
    if (is_array($n)) {
        return array_map('walk', $n);
    }
    return $n;
}

$parser = (new PhpParser\ParserFactory())->createForNewestSupportedVersion();
foreach (array_slice($argv, 1) as $f) {
    $src = file_get_contents($f);
    try {
        $tree = walk($parser->parse($src));
        $comments = [];
        foreach (PhpToken::tokenize($src) as $t) {
            if ($t->id === T_COMMENT || $t->id === T_DOC_COMMENT) {
                $comments[] = $t->text;
            }
        }
        echo json_encode(['tree' => $tree, 'comments' => $comments], JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE | JSON_PARTIAL_OUTPUT_ON_ERROR), "\n";
    } catch (Throwable $e) {
        echo json_encode(['error' => substr($e->getMessage(), 0, 200)], JSON_INVALID_UTF8_SUBSTITUTE), "\n";
    }
}
