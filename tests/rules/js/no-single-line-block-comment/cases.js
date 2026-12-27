/* note */
^^^^^^^^^^ no-single-line-block-comment
let a = 1;
/*! license */
^^^^^^^^^^^^^^ no-single-line-block-comment
/*+ hint */
^^^^^^^^^^^ no-single-line-block-comment
/* a \ */
^^^^^^^^^ no-single-line-block-comment
/* ?> */
^^^^^^^^ no-single-line-block-comment
/* eslint-disable no-console */
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ no-single-line-block-comment
/*global foo*/
^^^^^^^^^^^^^^ no-single-line-block-comment
/* @ts-ignore */
^^^^^^^^^^^^^^^^ ban-ts-comment
^^^^^^^^^^^^^^^^ no-single-line-block-comment
/* prettier-ignore */
^^^^^^^^^^^^^^^^^^^^^ no-single-line-block-comment
