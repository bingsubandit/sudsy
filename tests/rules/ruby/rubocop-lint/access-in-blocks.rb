class A
  params do
    private

    def a; end
  end

  private

  def b; end
end

class B
  private

  def_node_matcher :ok?, "(send nil? :x)"
end

class C
  included do
    private
#   ^^^^^^^ useless-access-modifier
  end
end
