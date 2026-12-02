begin
  run
rescue Exception => e
  log(e)
  raise
end

begin
  run
rescue Exception => e
^ no-broad-catch
  log(e)
end

begin
  run
rescue Exception => e
  handled?(e) || raise
end

begin
  run
rescue Exception => e
^ no-broad-catch
  raise e if retry?
end
