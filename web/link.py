#!/usr/bin/env python3
import os,sys
here=os.path.dirname(os.path.abspath(__file__))
args=[a for a in sys.argv[1:] if 'NODERAWFS' not in a and 'EXIT_RUNTIME' not in a]
# Compile upstream C++ at link time so the normal offline build needs no
# additional package manager or runtime fetch.
opt=here+'/vendor/meshoptimizer/'
args += ['-O3','-DNDEBUG',opt+'simplifier.cpp',opt+'vcacheoptimizer.cpp','-sMAXIMUM_MEMORY=4GB']
os.execvp('em++',['em++',*args,'--js-library',here+'/host.js','-sENVIRONMENT=worker','-sMODULARIZE=1','-sEXPORT_NAME=Rook','-sEXIT_RUNTIME=0','-sFORCE_FILESYSTEM=1','-sEXPORTED_RUNTIME_METHODS=HEAPU8,UTF8ToString,FS','-sEXPORTED_FUNCTIONS=_main,_reserve,_packages,_trace,_carried_text,_core_scripts,_player,_mouse_move,_mouse_motion,_mouse_button,_wheel,_focus,_pointer,_hear,_heard,_load,_still,_ask,_step,_key,_viewport,_density,_script,_logs,_profile,_profile_text,_position,_controls,_snapshot,_ptr,_stats,_assets,_job,_stress'])
