class A
  params do
    private

    def a; end
  end

  private
# ^^^^^^^ useless-access-modifier

  def b; end
end

class B
  included do
    private
  end
end
