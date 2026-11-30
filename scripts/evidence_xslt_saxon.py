"""One Saxon-HE compile of a stylesheet (evidence_xslt_tools.py): prints the compile exception text; the warnings go to stderr.
Usage: evidence_xslt_saxon.py <stylesheet>   (run with the Python of the saxonche venv)"""

import sys

from saxonche import PySaxonProcessor

with PySaxonProcessor(license=False) as proc:
    x = proc.new_xslt30_processor()
    try:
        x.compile_stylesheet(stylesheet_file=sys.argv[1])
        print("OK")
    except Exception as ex:  # the message holds every static error
        print("ERR")
        print(ex)
