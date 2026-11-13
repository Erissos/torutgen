"""Compatibility entry point for the current versioned release gate.
Historical Studio 0.2 packages remain preserved; no hard-coded old version is packaged here.
"""
from release import main
if __name__=='__main__':main()
