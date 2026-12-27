class A
  params do
    private

    def a; end
  end


  def b; end
end

class B
  included do
    private
  end
end
