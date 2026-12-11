@echo off
rem Esegue i controlli documentali di sviluppo dalla radice del repository.
python -B -m unittest scripts.test_check_publishable
if errorlevel 1 exit /b %errorlevel%
python scripts/check_publishable.py
exit /b %errorlevel%
